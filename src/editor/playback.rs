use super::{speaker::Speaker, trace, windows::Windows};
use gemma::{Error, LiveGraph, Progress, devices::Devices};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug)]
pub(super) enum Command {
    Play,
    Pause,
    Rate(f64),
    Step,
    Reset,
    Rehearse {
        until: Duration,
        busy: Option<String>,
    },
    Overflow,
}

#[derive(Clone, Debug)]
pub(super) struct Status {
    pub running: bool,
    pub active: bool,
    pub rate: f64,
    pub speed: f64,
    pub position: f64,
    pub slow: bool,
    pub fault: Option<String>,
    pub fell: Option<(Instant, String)>,
    anchor: Instant,
    origin: f64,
}

impl Status {
    pub fn paused() -> Self {
        Self {
            running: false,
            speed: 0.,
            ..Self::default()
        }
    }

    pub fn runs(&self) -> bool {
        self.running && self.fault.is_none()
    }

    pub fn moves(&self) -> bool {
        self.runs() && self.active
    }

    fn wall(&self, now: Instant) -> f64 {
        let elapsed = if self.runs() {
            now.saturating_duration_since(self.anchor).as_secs_f64() * self.rate
        } else {
            0.
        };
        (self.origin + elapsed).max(self.position)
    }

    fn shown(&self, now: Instant) -> f64 {
        if self.active {
            self.position
        } else {
            self.wall(now)
        }
    }

    pub fn time(&self, now: Instant) -> String {
        let digits = if self.runs() { 1 } else { 2 };
        format!("{:.*} s", digits, self.shown(now))
    }

    pub fn next_time(&self, now: Instant) -> Option<Duration> {
        let ticks = self.shown(now) * 10.;
        let wait = ((ticks + 0.5).floor() + 0.5 - ticks) / (10. * self.rate);
        (self.runs() && !self.active).then(|| Duration::from_secs_f64(wait))
    }

    pub fn looks_like(&self, other: &Self) -> bool {
        self.running == other.running
            && self.active == other.active
            && self.rate == other.rate
            && self.slow == other.slow
            && self.fault == other.fault
            && self.fell == other.fell
            && (!self.slow || self.speed == other.speed)
            && (self.runs() || self.position == other.position)
    }
}

impl Default for Status {
    fn default() -> Self {
        Self {
            running: true,
            active: false,
            rate: 1.,
            speed: 1.,
            position: 0.,
            slow: false,
            fault: None,
            fell: None,
            anchor: Instant::now(),
            origin: 0.,
        }
    }
}

const WINDOW: Duration = Duration::from_millis(8);
const MISSED: Duration = Duration::from_secs(1);
const TRUST: Duration = Duration::from_secs(3);
const PROVEN: Duration = Duration::from_secs(2);
const UNSEEN: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_millis(250);
const SHORT: Duration = Duration::from_millis(60);
const SUSTAINED: Duration = Duration::from_secs(3);
const RESULTS: Duration = Duration::from_millis(16);
const AGAIN: Duration = Duration::from_secs(1);
const STEADY: Duration = Duration::from_secs(10);

pub(super) struct Playback {
    pub status: Status,
    pub progress: Progress,
    pub held: bool,
    opening: bool,
    pub alone: bool,
    rises: bool,
    began: Instant,
    seen: Instant,
    window: Duration,
    slice: Duration,
    measurement: (Instant, f64),
    slow_since: Option<Instant>,
    trust: Duration,
    aimed: Instant,
    speaker: Speaker,
    pub devices: Option<Devices>,
    pub windows: Windows,
    pub walked: Arc<AtomicU64>,
    pub visits: Arc<AtomicU64>,
}

impl Playback {
    pub fn new(now: Instant) -> Self {
        Self::with_status(now, Status::default())
    }

    pub fn opening(now: Instant) -> Self {
        Self {
            opening: true,
            ..Self::new(now)
        }
    }

    pub fn held(now: Instant) -> Self {
        Self {
            held: true,
            ..Self::with_status(now, Status::paused())
        }
    }

    fn with_status(now: Instant, status: Status) -> Self {
        Self {
            status: Status {
                anchor: now,
                ..status
            },
            progress: Progress::default(),
            held: false,
            opening: false,
            alone: false,
            rises: false,
            began: now,
            seen: now,
            window: WINDOW,
            slice: WINDOW,
            measurement: (now, 0.),
            slow_since: None,
            trust: Duration::ZERO,
            aimed: now,
            speaker: Speaker::default(),
            devices: None,
            windows: Windows::default(),
            walked: Arc::default(),
            visits: Arc::default(),
        }
    }

    fn visit(&self) -> Option<u64> {
        let visit = self.visits.load(Ordering::Relaxed);
        visit.is_multiple_of(2).then_some(visit)
    }

    fn performs(&self) -> bool {
        self.visit().is_some()
            && self.status.running
            && !self.held
            && !self.opening
            && self.status.fault.is_none()
    }

    fn touch(&self, live: &mut LiveGraph) -> Result<(), String> {
        live.perform(self.performs()).map_err(|e| e.to_string())?;
        let mut news = self.devices.as_ref().map(Devices::news).unwrap_or_default();
        news.extend(self.windows.news());
        if news.is_empty() {
            return Ok(());
        }
        live.touch(&news).map_err(|e| e.to_string())
    }

    pub fn sent(&self, live: &mut LiveGraph) -> Vec<String> {
        if !self.performs() {
            let _ = live.perform(false);
        }
        let mut sent = live.sent();
        sent.extend(self.devices.iter().flat_map(Devices::sent));
        sent
    }

    pub fn tend(&self, live: &mut LiveGraph) {
        let Some(devices) = &self.devices else { return };
        if let Some(watched) = live.watched() {
            self.windows.follow(&watched);
            devices.watch(watched);
        }
        let Progress { steps, next, .. } = self.progress;
        devices.drive(live.driven(), steps, next.is_none());
        devices.play(self.performs());
        devices.say(live.said());
    }

    fn speak(&mut self, live: &mut LiveGraph) {
        self.tend(live);
        if !self.held {
            let (anchor, origin, rate) = (self.status.anchor, self.status.origin, self.status.rate);
            let visit = self.visit();
            self.speaker.follow(live, &self.status, visit, |time| {
                let after = Duration::from_secs_f64((time - origin).abs() / rate);
                if time < origin {
                    anchor.checked_sub(after).unwrap_or(anchor)
                } else {
                    anchor + after
                }
            });
        }
    }

    fn wall_position(&self, now: Instant) -> f64 {
        self.status.wall(now)
    }

    fn asleep(&self) -> bool {
        self.progress.tick.is_some() && self.progress.next.is_none()
    }

    pub fn target(&self, now: Instant) -> Duration {
        let wall = self.wall_position(now);
        Duration::from_secs_f64(if self.asleep() {
            wall
        } else {
            wall.min(self.progress.next.unwrap_or(self.progress.time))
        })
    }

    pub fn presentation_time(&self, now: Instant) -> Duration {
        Duration::from_secs_f64(if self.progress.next.is_none() {
            self.wall_position(now)
        } else {
            self.progress.time
        })
    }

    fn sleep_until(&self, position: f64, now: Instant) -> Duration {
        Duration::from_secs_f64(((position - self.wall_position(now)) / self.status.rate).max(0.))
    }

    pub fn sleep_until_next(&self, now: Instant) -> Option<Duration> {
        let next = self.progress.next.filter(|_| self.status.runs())?;
        Some(self.sleep_until(next, now))
    }

    fn window_end(&self) -> Option<f64> {
        let next = self.progress.next?;
        let period = next - self.progress.time;
        if self.progress.listening || period <= 0. {
            return Some(next);
        }
        let ticks = (self.window.as_secs_f64() * self.status.rate / period + 1e-6).floor();
        Some(next + (ticks - 1.).max(0.) * period)
    }

    pub fn sleep_until_window(&self, now: Instant) -> Option<Duration> {
        let end = self.window_end().filter(|_| self.status.runs())?;
        Some(self.sleep_until(end, now))
    }

    pub fn window_due(&self, now: Instant) -> bool {
        self.sleep_until_window(now)
            .is_some_and(|wait| wait.is_zero())
    }

    pub fn due(&self, now: Instant) -> bool {
        self.sleep_until_next(now)
            .is_some_and(|wait| wait.is_zero())
    }

    fn late(&self, now: Instant) -> Option<Duration> {
        let end = self.window_end().filter(|_| self.status.runs())?;
        let late = (self.wall_position(now) - end) / self.status.rate;
        let period = self.progress.next? - self.progress.time;
        let usual = (period / self.status.rate).max(self.window.as_secs_f64());
        (late > usual).then(|| Duration::from_secs_f64(late))
    }

    pub fn hides(&self, now: Instant, drawn: Instant) -> bool {
        let recent = now.saturating_duration_since(drawn) < UNSEEN;
        recent && !self.trust.is_zero() && self.late(now).is_some()
    }

    fn aim(&mut self, now: Instant) -> Option<(Duration, bool)> {
        let end = self.window_end().filter(|_| self.status.fault.is_none())?;
        let since = now.saturating_duration_since(self.aimed);
        self.aimed = self.aimed.max(now);
        let mut leap = false;
        if let Some(late) = self.late(now) {
            let trust = std::mem::take(&mut self.trust);
            let left = trust.saturating_sub(since);
            if late <= MISSED && !left.is_zero() {
                self.trust = left;
            } else if late > MISSED && trust >= PROVEN {
                leap = true;
            } else {
                (self.status.origin, self.status.anchor) = (end, now);
            }
        } else {
            self.trust = (self.trust + since).min(TRUST);
        }
        Some((Duration::from_secs_f64(self.wall_position(now)), leap))
    }

    pub fn sleep_until_look(&self, now: Instant) -> Option<Duration> {
        if self.status.fault.is_some() {
            let since = now.saturating_duration_since(self.seen);
            return (self.rises && !self.held).then(|| AGAIN.saturating_sub(since));
        }
        let paused = !self.status.running;
        if self.held || !paused && self.progress.next.is_some() {
            return None;
        }
        let results = (paused && self.progress.running > 0).then_some(RESULTS);
        let look = self.progress.look.map(|seconds| {
            Duration::from_secs_f64(seconds)
                .saturating_sub(now.saturating_duration_since(self.seen))
        });
        results.into_iter().chain(look).min()
    }

    fn anchor(&mut self, now: Instant, position: f64) {
        self.status.anchor = now;
        self.aimed = now;
        self.status.origin = position;
        self.measurement = (now, position);
        self.slow_since = None;
        self.status.slow = false;
        self.status.speed = if self.status.runs() {
            self.status.rate
        } else {
            0.
        };
    }

    fn observe(&mut self, now: Instant, progress: Progress) {
        gemma::profiler::count("ticks", progress.steps as u64);
        self.walked
            .fetch_add(progress.steps as u64, Ordering::Relaxed);
        if progress.restarted {
            self.restart(now);
        }
        let previous = self.progress;
        self.progress = progress;
        self.seen = now;
        self.status.position = progress.time;
        self.status.active = progress.next.is_some();
        if !self.status.runs() {
            return;
        }
        if previous.next.is_none() || !self.status.active {
            if previous.next.is_some() != self.status.active {
                self.anchor(now, progress.time);
            }
            return;
        }

        let elapsed = now
            .saturating_duration_since(self.measurement.0)
            .as_secs_f64();
        if elapsed >= 0.25 {
            let rate = self.status.rate;
            let speed = (progress.time - self.measurement.1) / elapsed;
            self.status.speed = speed;
            self.measurement = (now, progress.time);
            if speed < 0.95 * rate {
                let since = *self.slow_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= SUSTAINED {
                    self.status.slow = true;
                }
            } else {
                self.slow_since = None;
                if speed >= 0.98 * rate {
                    self.status.slow = false;
                }
            }
        }
    }

    pub fn fault(&mut self, error: String) {
        if self.alone {
            eprintln!("gemma play: {error}");
        }
        self.seen = Instant::now();
        let error = trace::message(&error).to_owned();
        if self.status.fault.replace(error.clone()).is_none() {
            let last = self.status.fell.replace((self.seen, error));
            let steady = last.is_none_or(|(at, _)| self.seen.duration_since(at) >= STEADY);
            self.rises = self.alone || steady;
        }
        self.speaker.rest();
        if let Some(devices) = &self.devices {
            devices.play(false);
        }
        self.anchor(Instant::now(), self.progress.time);
    }

    pub fn restart(&mut self, now: Instant) {
        self.devices.iter().for_each(Devices::rest);
        self.progress = Progress::default();
        self.status.fault = None;
        self.status.position = 0.;
        self.status.active = false;
        self.trust = Duration::ZERO;
        self.began = now;
        self.anchor(now, 0.);
    }

    pub fn shows_in(&self, now: Instant) -> Option<Duration> {
        let begun = self.progress.tick.is_some() && self.status.fault.is_none();
        let since = now.saturating_duration_since(self.began);
        let settled = self.progress.running == 0;
        begun.then(|| {
            if settled {
                Duration::ZERO
            } else {
                AGAIN.saturating_sub(since)
            }
        })
    }

    pub fn command(
        &mut self,
        live: &mut LiveGraph,
        command: Command,
        now: Instant,
    ) -> Result<Option<String>, String> {
        if self.status.fault.is_some() && !matches!(command, Command::Reset) {
            return Ok(None);
        }
        let mut late = None;
        self.held = false;
        if self.asleep() {
            self.advance(live, self.target(now))?;
        }
        match command {
            Command::Overflow => {
                return Err("Too many changes came at once.".into());
            }
            Command::Reset => {
                self.status.fell = None;
                live.reset().map_err(|e| e.to_string())?;
                self.restart(now);
            }
            Command::Rehearse { until, busy } => {
                self.status.running = false;
                live.perform(false).map_err(|e| e.to_string())?;
                live.reset().map_err(|e| e.to_string())?;
                self.restart(now);
                while !self.progress.reached {
                    match live.rehearse_to(until, crate::shot::NOW, busy.as_deref()) {
                        Ok(progress) => self.observe(now, progress),
                        Err(Error::Late(why)) => {
                            live.reset().map_err(|e| e.to_string())?;
                            self.restart(now);
                            self.status.fell = Some((now, trace::message(&why).to_owned()));
                            break;
                        }
                        Err(error) => return Err(error.to_string()),
                    }
                }
            }
            Command::Rate(rate) => self.status.rate = rate,
            Command::Play => (self.status.running, self.opening) = (true, false),
            Command::Pause => self.status.running = false,
            Command::Step => {
                self.status.running = false;
                live.perform(false).map_err(|e| e.to_string())?;
                match live.step() {
                    Ok(progress) => self.observe(now, progress),
                    Err(Error::Late(why)) => {
                        late = Some(format!("No step was made. {}", trace::message(&why)));
                    }
                    Err(error) => return Err(error.to_string()),
                }
            }
        }
        self.start(live, now)?;
        Ok(late)
    }

    fn start(&mut self, live: &mut LiveGraph, now: Instant) -> Result<(), String> {
        self.anchor(now, self.progress.time);
        let woken = live.perform(self.performs()).map_err(|e| e.to_string())?;
        if self.progress.tick.is_none() {
            self.advance(live, Duration::ZERO)?;
        } else if woken {
            self.advance(live, self.target(now))?;
        }
        self.speak(live);
        Ok(())
    }

    pub fn sleep(&mut self, live: &mut LiveGraph) {
        let now = Instant::now();
        if self.asleep()
            && self.status.runs()
            && let Err(error) = self.advance(live, self.target(now))
        {
            self.fault(error);
        }
        self.speaker.leave();
        let _ = live.perform(false);
        self.tend(live);
    }

    pub fn wake(&mut self, live: &mut LiveGraph) {
        if !self.held
            && self.status.fault.is_none()
            && let Err(error) = self.start(live, Instant::now())
        {
            self.fault(error);
        }
    }

    pub fn advance(&mut self, live: &mut LiveGraph, target: Duration) -> Result<bool, String> {
        if self.held || self.status.fault.is_some() {
            let now = Instant::now();
            if self.sleep_until_look(now) != Some(Duration::ZERO) {
                return Ok(false);
            }
            self.status.fault = None;
            let fell = self.status.fell.take();
            let result = self.command(live, Command::Reset, now);
            self.status.fell = fell;
            return result.map(|_| true);
        }
        self.touch(live)?;
        let dispatch = Instant::now();
        let progress = if self.asleep() {
            live.sleep_to(target)
        } else {
            live.advance_to(target, 1)
        };
        self.take_in(live, dispatch, progress)
    }

    fn take_in(
        &mut self,
        live: &mut LiveGraph,
        dispatch: Instant,
        progress: Result<Progress, Error>,
    ) -> Result<bool, String> {
        let progress = match progress {
            Err(Error::Late(_)) => return Ok(false),
            progress => progress.map_err(|e| e.to_string())?,
        };
        self.observe(dispatch, progress);
        if progress.restarted {
            self.devices.iter().for_each(Devices::rest);
        }
        if progress.restarted && live.perform(self.performs()).map_err(|e| e.to_string())? {
            let again = live.advance_to(Duration::from_secs_f64(progress.time), 1);
            self.observe(dispatch, again.map_err(|e| e.to_string())?);
        }
        if progress.tick.is_some()
            && std::mem::take(&mut self.opening)
            && live.listens().map_err(|e| e.to_string())?
        {
            self.status.running = false;
            self.anchor(dispatch, progress.time);
        }
        self.speak(live);
        Ok(progress.steps > 0 || progress.io_changed)
    }

    pub fn finish_tick(&mut self, live: &mut LiveGraph, edit: Instant) -> Result<(), String> {
        let now = Instant::now();
        let Some(wait) = self.sleep_until_next(now) else {
            return Ok(());
        };
        let patience = (edit + PATIENCE).saturating_duration_since(now);
        if wait <= patience.max(SHORT) {
            std::thread::sleep(wait);
            let next = self.progress.next.unwrap_or(self.progress.time);
            self.advance(live, Duration::from_secs_f64(next))?;
        }
        Ok(())
    }

    pub fn play(&mut self, live: &mut LiveGraph, at: Instant) -> Result<bool, String> {
        let Some((target, leap)) = self.aim(at) else {
            return Ok(false);
        };
        self.touch(live)?;
        let dispatch = Instant::now();
        let progress = if leap {
            live.catch_up_to(target)
        } else {
            self.speaker.listen(live);
            live.play_to(target, self.slice)
        };
        self.take_in(live, dispatch, progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shown::look;

    fn single(start: Instant) -> Playback {
        Playback {
            window: Duration::ZERO,
            ..Playback::new(start)
        }
    }

    fn tick(time: f64, interval: f64) -> Progress {
        Progress {
            reached: true,
            time,
            next: Some(((time + interval) * 1e6).round() / 1e6),
            ..Default::default()
        }
    }

    #[test]
    fn the_clock_starts_over_after_a_fault_but_a_second_one_soon_stops_it() {
        let start = Instant::now();
        for running in [true, false] {
            let mut clock = single(start);
            clock.status.running = running;
            for (first, alone) in [(true, false), (false, false), (false, true)] {
                clock.alone = alone;
                clock.observe(start, tick(0., 0.01));
                clock.fault("Broken".into());
                let later = Instant::now() + AGAIN;
                assert!(!clock.due(later) && clock.target(later).is_zero());
                assert_eq!(clock.shows_in(later), None);
                let wait = (first || alone).then_some(Duration::ZERO);
                assert_eq!(clock.sleep_until_look(later), wait);
                assert_ne!(clock.sleep_until_look(start), Some(Duration::ZERO));
                clock.restart(later);
                clock.observe(later, tick(0., 0.01));
                assert_eq!(clock.sleep_until_next(later).is_some(), running);
                assert!(clock.status.fell.is_some());
            }
        }
    }

    #[test]
    fn a_window_keeps_its_picture_until_all_is_loaded_or_a_second_has_passed() {
        let start = Instant::now();
        let mut clock = single(start);
        clock.restart(start);
        assert_eq!(clock.shows_in(start), None);
        let running = |running| Progress {
            running,
            tick: Some(0),
            ..tick(0., 0.01)
        };
        clock.observe(start, running(1));
        assert_eq!(clock.shows_in(start), Some(AGAIN));
        assert_eq!(clock.shows_in(start + AGAIN), Some(Duration::ZERO));
        clock.observe(start, running(0));
        assert_eq!(clock.shows_in(start), Some(Duration::ZERO));
    }

    #[test]
    fn the_shown_time_goes_on_while_nothing_happens() {
        let start = Instant::now();
        let mut status = single(start).status;
        status.rate = 2.;
        let mut now = start + Duration::from_millis(1);
        for shown in ["0.0 s", "0.1 s", "0.2 s", "0.3 s"] {
            assert_eq!(status.time(now), shown);
            now += status.next_time(now).unwrap() + Duration::from_micros(1);
        }
        assert!(now < start + Duration::from_millis(180));
        status.active = true;
        assert_eq!(status.time(now), "0.0 s");
    }

    fn beat(tick: u64, hz: f64, reached: bool) -> Progress {
        Progress {
            reached,
            time: tick as f64 / hz,
            next: Some((tick + 1) as f64 / hz),
            ..Default::default()
        }
    }

    struct Show {
        clock: Playback,
        now: Instant,
        hz: f64,
        tick: u64,
        ran: u64,
        leaps: u32,
        lost: f64,
    }

    impl Show {
        fn new(hz: f64, rate: f64) -> Self {
            let now = Instant::now();
            let mut clock = Playback::new(now);
            clock.status.rate = rate;
            clock.observe(now, beat(0, hz, true));
            Self {
                clock,
                now,
                hz,
                tick: 0,
                ran: 0,
                leaps: 0,
                lost: 0.,
            }
        }

        fn run(&mut self, seconds: f64, cost: f64) {
            let (cost, end) = (Duration::from_secs_f64(cost), seconds + self.elapsed());
            while self.elapsed() < end {
                self.now += self.clock.sleep_until_window(self.now).unwrap();
                let wall = self.clock.wall_position(self.now);
                let (target, leap) = self.clock.aim(self.now).unwrap();
                self.lost += wall - target.as_secs_f64();
                let goal = (target.as_secs_f64() * self.hz + 1e-6) as u64;
                let (dispatch, stop) = (self.now, self.now + WINDOW);
                if leap {
                    self.leaps += 1;
                    self.tick = goal - 1;
                }
                while self.tick < goal && (self.now < stop || self.now == dispatch) {
                    self.tick += 1;
                    self.ran += 1;
                    self.now += cost;
                }
                let progress = beat(self.tick, self.hz, self.tick == goal);
                self.clock.observe(dispatch, progress);
            }
        }

        fn elapsed(&self) -> f64 {
            (self.now - self.clock.status.anchor).as_secs_f64()
                + (self.clock.status.origin + self.lost) / self.clock.status.rate
        }

        fn hang(&mut self, seconds: f64) {
            self.now += Duration::from_secs_f64(seconds);
        }

        fn late(&self) -> f64 {
            self.elapsed() - (self.clock.progress.time + self.lost) / self.clock.status.rate
        }
    }

    #[test]
    fn a_project_that_keeps_up_loses_no_time_and_makes_up_for_a_stall() {
        for rate in [0.25, 1., 4.] {
            for hz in [24., 120., 1000.] {
                let mut show = Show::new(hz, rate);
                show.run(4., 0.0001);
                for seconds in [0.05, 0.4, 0.95] {
                    show.hang(seconds);
                    show.run(1., 0.0001);
                    assert!(show.late() < 0.01 + 1. / hz / rate, "{hz} {rate}");
                }
                assert_eq!((show.ran, show.leaps), (show.tick, 0));
                assert!(show.lost < 1e-6 && !show.clock.status.slow);
            }
        }
    }

    #[test]
    fn a_long_hang_is_one_leap_and_the_next_one_soon_after_it_is_lost() {
        let mut show = Show::new(120., 1.);
        show.run(4., 0.001);
        show.hang(7.);
        show.run(1., 0.001);
        assert!(show.leaps == 1 && show.late() < 0.02 && show.lost < 1e-6);
        show.hang(7.);
        show.run(1., 0.001);
        assert!(show.leaps == 1 && (show.lost - 7.).abs() < 0.02);
        assert!(!show.clock.status.slow);
    }

    #[test]
    fn a_hang_at_the_start_is_lost() {
        let mut show = Show::new(120., 1.);
        show.hang(0.5);
        show.run(1., 0.001);
        assert!(show.leaps == 0 && (show.lost - 0.5).abs() < 0.02);
    }

    #[test]
    fn a_project_that_is_too_heavy_slows_down_and_never_runs_ahead() {
        for cost in [0.0085, 0.02, 0.3, 1.5] {
            let mut show = Show::new(120., 1.);
            show.run(4., 0.001);
            show.run(20., cost);
            assert!(show.leaps <= 1);
            let (ran, leaps, at) = (show.ran, show.leaps, show.tick);
            show.run(20., cost);
            assert_eq!((show.tick - at, show.leaps), (show.ran - ran, leaps));
            assert!(show.late() < 0.05 + cost, "{cost}: {}", show.late());
            assert_eq!(show.clock.status.slow, cost > 0.01);
            show.run(6., 0.001);
            assert!(!show.clock.status.slow && show.late() < 0.02);
        }
    }

    #[test]
    fn pictures_wait_for_missed_ticks_but_not_for_long() {
        let mut show = Show::new(120., 1.);
        let drawn = show.now + Duration::from_secs(5);
        show.run(4., 0.001);
        assert!(!show.clock.hides(show.now, show.now));
        show.hang(0.5);
        assert!(show.clock.hides(show.now, show.now));
        assert!(!show.clock.hides(drawn, drawn - UNSEEN));
        show.run(10., 0.05);
        assert!(!show.clock.hides(show.now, show.now));
    }

    #[test]
    fn a_sleeping_graph_wakes_at_the_present_time() {
        let start = Instant::now();
        let mut clock = single(start);
        clock.observe(
            start,
            Progress {
                tick: Some(0),
                ..Default::default()
            },
        );
        for ms in [10, 40, 75, 100] {
            let submitted = start + Duration::from_millis(ms);
            let dispatch = start + Duration::from_millis(ms + 500);
            let position = clock.target(submitted);
            assert_eq!(position, Duration::from_millis(ms));
            assert_eq!(clock.presentation_time(submitted), position);
            clock.observe(
                dispatch,
                Progress {
                    time: position.as_secs_f64(),
                    tick: Some(ms),
                    ..Default::default()
                },
            );
            assert_eq!(clock.sleep_until_next(dispatch), None);
        }
    }

    #[test]
    fn displays_show_the_tick_of_the_values_and_never_the_time_after_it() {
        let start = Instant::now();
        let mut clock = single(start);
        clock.observe(start, tick(0.039, 0.001));
        for us in [0, 400, 999, 1000, 5000] {
            let now = start + Duration::from_micros(us);
            assert_eq!(clock.presentation_time(now), Duration::from_millis(39));
        }
    }

    #[test]
    fn intentional_slow_motion_and_pauses_do_not_warn() {
        let start = Instant::now();
        let mut clock = single(start);
        clock.status.rate = 0.25;
        clock.anchor(start, 0.);
        for i in 1..=12 {
            let time = i as f64 / 4.;
            let now = start + Duration::from_secs(i);
            clock.observe(
                now,
                Progress {
                    time,
                    next: Some(time + 0.125),
                    ..Default::default()
                },
            );
            assert_eq!(clock.status.speed, 0.25);
            assert_eq!(
                clock.sleep_until_next(now),
                Some(Duration::from_millis(500))
            );
            assert!(!clock.status.slow);
        }
        clock.status.running = false;
        clock.anchor(start + Duration::from_secs(12), 3.);
        assert_eq!(
            clock.target(start + Duration::from_secs(60)),
            Duration::from_secs(3)
        );
        assert_eq!(
            clock.sleep_until_next(start + Duration::from_secs(60)),
            None
        );
    }

    #[tokio::test]
    async fn pause_step_reset_and_resume_use_the_graph_rate() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "tick",
                r#"export default {
            remembers:true, everyTick:true, outputs:{n:number()},
            execute({previous}) {
              return {n:(previous?.outputs.n ?? 0)+1};
            }
        }"#,
            )
            .await
            .unwrap();
        let graph =
            serde_json::from_str(r#"{"ticks":2000,"nodes":{"t":{"kind":"tick"}}}"#).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let start = Instant::now();
        let mut clock = single(start);
        clock.command(&mut live, Command::Pause, start).unwrap();
        assert_eq!(clock.progress.next, Some(0.0005));
        for i in 1..=10 {
            clock.command(&mut live, Command::Step, start).unwrap();
            assert_eq!(clock.status.position, i as f64 / 2000.);
            assert!(!clock.status.running);
        }
        clock.command(&mut live, Command::Reset, start).unwrap();
        assert_eq!(clock.progress.next, Some(0.0005));
        assert_eq!(clock.progress.time, 0.);
        assert!(!clock.status.running);
        clock.command(&mut live, Command::Rate(2.), start).unwrap();
        clock.command(&mut live, Command::Play, start).unwrap();
        assert_eq!(
            clock.sleep_until_next(start),
            Some(Duration::from_micros(250))
        );
        let target = clock.target(start + Duration::from_secs(10));
        assert_eq!(target, Duration::from_micros(500));
        clock.advance(&mut live, target).unwrap();
        assert_eq!(clock.progress.steps, 1);
        assert_eq!(clock.progress.tick, Some(1));
        assert_eq!(clock.progress.next, Some(0.001));
        clock.command(&mut live, Command::Reset, start).unwrap();
        assert_eq!(clock.progress.time, 0.);
    }

    #[tokio::test]
    async fn a_rehearsal_waits_for_work_in_the_background_or_for_the_first_report_of_one_node() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "slow",
                "export default { inputs: { n:input(number(), 1) }, outputs:{n:number()},
                    async execute({inputs, report}) {
                        await Bun.sleep(30);
                        report(inputs.n);
                        if (inputs.n === 0) await Promise.withResolvers().promise;
                        await Bun.sleep(30);
                        return {n:inputs.n === null ? null : inputs.n + 1};
                    } }",
            )
            .await
            .unwrap();
        let graph = r#"{
            "ticks":1000,
            "nodes":{
                "a":{"kind":"slow"},
                "b":{"kind":"slow","inputs":{"n":"a.n"}},
                "c":{"kind":"slow","settings":{"n":0}}
            }
        }"#;
        let mut live = engine.live(&serde_json::from_str(graph).unwrap()).unwrap();
        let mut clock = Playback::held(Instant::now());
        assert!(!clock.advance(&mut live, Duration::ZERO).unwrap());
        assert!(live.settle(Duration::ZERO).unwrap());
        let ids = ["b", "c"].map(String::from);
        for ms in [0, 2, 90] {
            let until = Duration::from_millis(ms);
            let busy = Some("c".into());
            let rehearse = Command::Rehearse { until, busy };
            clock.command(&mut live, rehearse, Instant::now()).unwrap();
            assert_eq!(clock.progress.tick, Some(ms));
            live.refresh_at(&ids, until).unwrap();
            assert_eq!(live.results()["b"]["n"], serde_json::json!(3));
            let frame = look(&mut live, &ids, None);
            assert_eq!(frame.displays["c"]["busy"], true);
        }
    }

    #[test]
    fn a_window_holds_the_ticks_of_eight_milliseconds_at_every_speed() {
        let start = Instant::now();
        for (rate, interval, ticks) in [
            (1., 0.001, 8.),
            (0.25, 0.001, 2.),
            (4., 0.001, 32.),
            (1., 1. / 60., 1.),
            (1., 1., 1.),
        ] {
            let mut clock = Playback::new(start);
            clock.status.rate = rate;
            clock.observe(start, tick(0., interval));
            let ticks = clock.window_end().unwrap() / clock.progress.next.unwrap() / ticks;
            assert!((ticks - 1.).abs() < 1e-9, "{rate} {interval}: {ticks}");
        }
        let mut clock = Playback::new(start);
        clock.observe(
            start,
            Progress {
                listening: true,
                ..tick(0., 0.001)
            },
        );
        assert_eq!(clock.window_end(), Some(0.001));
    }

    #[test]
    fn a_preview_inside_a_window_does_not_shift_the_clock() {
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.observe(start, tick(0., 0.001));
        let now = start + Duration::from_micros(3400);
        assert!(clock.due(now) && !clock.window_due(now));
        clock.observe(now, tick(0.003, 0.001));
        assert!(!clock.due(now));
        assert_eq!(clock.target(now), Duration::from_micros(3400));
        assert_eq!(
            clock.sleep_until_next(now),
            Some(Duration::from_micros(600))
        );
        assert_eq!(
            clock.sleep_until_window(now),
            Some(Duration::from_micros(7600))
        );
    }

    #[tokio::test]
    async fn a_window_commits_every_tick_and_takes_edits_in_between() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .register(
                "log",
                r#"export default {
            remembers:true, everyTick:true, settings: { level: setting(number(), 0) }, outputs:{log:any()},
            execute({previous, config, tick}) {
              return {log:[...(previous?.outputs.log ?? []), [tick, config.level]]};
            }
        }"#,
            )
            .await
            .unwrap();
        let mut graph: gemma::Graph =
            serde_json::from_str(r#"{"ticks":1000,"nodes":{"t":{"kind":"log"}}}"#).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let start = Instant::now();
        let mut clock = Playback {
            slice: Duration::MAX,
            ..Playback::new(start)
        };
        clock.advance(&mut live, Duration::ZERO).unwrap();
        clock.anchor(start, 0.);
        let edit = start + Duration::from_micros(3500);
        assert!(clock.play(&mut live, edit).unwrap());
        assert_eq!(clock.progress.tick, Some(3));
        assert_eq!(clock.progress.steps, 3);
        graph.nodes[0].config.insert("level".into(), 1.into());
        live.update(&graph).unwrap();
        clock.anchor(start, 0.);
        assert!(
            clock
                .play(&mut live, start + Duration::from_secs(5))
                .unwrap()
        );
        assert_eq!(clock.progress.tick, Some(11));
        let shown = look(&mut live, &["t".into()], None);
        assert!(shown.errors.is_empty());
        live.refresh_at(&["t".into()], Duration::from_millis(11))
            .unwrap();
        let log = live.results()["t"]["log"].as_array().unwrap();
        let expected: Vec<_> = (0..=11)
            .map(|tick| serde_json::json!([tick, i32::from(tick > 3)]))
            .collect();
        assert_eq!(log, &expected);
    }
}
