use super::{speaker::Speaker, trace, windows::Windows};
use crate::{
    peers::{Ferry, Fleet, Lender, Update},
    settings,
};
use gemma::{Error, LiveGraph, Progress, devices::Devices, touch, words};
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
    pub presents: bool,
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
        words::clock(whole(self.shown(now)))
    }

    pub fn next_time(&self, now: Instant) -> Option<Duration> {
        let shown = self.shown(now);
        let wait = (whole(shown) as f64 + 1. - shown) / self.rate;
        (self.runs() && !self.active).then(|| Duration::from_secs_f64(wait))
    }

    pub fn step(&self, hz: u32) -> u32 {
        let since = (self.position + SLACK - self.second() as f64).max(0.);
        ((since * f64::from(hz)) as u32).min(hz - 1)
    }

    pub fn second(&self) -> u64 {
        whole(self.position)
    }

    pub fn looks_like(&self, other: &Self) -> bool {
        self.presents == other.presents
            && self.running == other.running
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
            presents: false,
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

const SLACK: f64 = 1e-6;

fn whole(seconds: f64) -> u64 {
    (seconds + SLACK) as u64
}

const SUSTAINED: Duration = Duration::from_secs(3);
const RESULTS: Duration = Duration::from_millis(16);
const AGAIN: Duration = Duration::from_secs(1);
const STEADY: Duration = Duration::from_secs(10);

pub(super) struct Playback {
    pub owner: gemma::profiler::Owner,
    pub status: Status,
    pub progress: Progress,
    pub held: bool,
    opening: bool,
    queued: usize,
    pub alone: Option<&'static str>,
    rises: bool,
    began: Instant,
    seen: Instant,
    measurement: (Instant, f64),
    slow_since: Option<Instant>,
    speaker: Speaker,
    pub devices: Option<Devices>,
    pub windows: Windows,
    pub ferry: Ferry,
    pub fleet: Option<Fleet>,
    pub lender: Option<Lender>,
    pub screens: std::collections::BTreeSet<String>,
    told: Option<(bool, Option<String>)>,
    run: Option<u64>,
    memories: std::collections::BTreeMap<String, serde_json::Value>,
    applying: Option<smol::channel::Sender<Result<(), String>>>,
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
            owner: Default::default(),
            status: Status {
                anchor: now,
                ..status
            },
            progress: Progress::default(),
            held: false,
            opening: false,
            queued: 0,
            alone: None,
            rises: false,
            began: now,
            seen: now,
            measurement: (now, 0.),
            slow_since: None,
            speaker: Speaker::default(),
            devices: None,
            windows: Windows::default(),
            ferry: Ferry::default(),
            fleet: None,
            lender: None,
            screens: Default::default(),
            told: Default::default(),
            run: None,
            memories: Default::default(),
            applying: None,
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

    fn touch(&mut self, live: &mut LiveGraph) -> Result<bool, String> {
        self.follow(live)?;
        self.ferry.pass(live).map_err(|e| e.to_string())?;
        live.perform(self.performs()).map_err(|e| e.to_string())?;
        let mut news = self.devices.as_ref().map(Devices::news).unwrap_or_default();
        news.extend(self.windows.news());
        if news.is_empty() {
            return Ok(false);
        }
        live.touch(&news).map_err(|e| e.to_string())?;
        Ok(true)
    }

    fn tell(&self) {
        let Status { rate, origin, .. } = self.status;
        let runs = self.status.runs() && !self.held && self.progress.tick.is_some();
        self.ferry.tell(runs, rate, origin, self.status.anchor);
    }

    fn follow(&mut self, live: &mut LiveGraph) -> Result<(), String> {
        if !self.ferry.busy() {
            return Ok(());
        }
        if !self.ferry.follows() {
            if let Some(lead) = self.ferry.resume() {
                let now = Instant::now();
                let time = lead.time(now);
                live.join(Duration::from_secs_f64(time))
                    .map_err(|e| e.to_string())?;
                self.restart(now);
                self.status.running = lead.running;
                self.status.rate = lead.rate;
                self.anchor(now, time);
                self.status.position = time;
                self.progress.time = time;
            }
            return Ok(());
        }
        let Some(lead) = self.ferry.lead() else {
            self.status.running = false;
            return Ok(());
        };
        if self.run != Some(lead.run) {
            let now = Instant::now();
            let time = Duration::from_secs_f64(lead.time(now).max(0.));
            live.join(time).map_err(|e| e.to_string())?;
            self.ferry.joined(lead.run);
            self.restart(now);
            self.run = Some(lead.run);
        }
        live.recall(&std::mem::take(&mut self.memories))
            .map_err(|e| e.to_string())?;
        self.status.running = lead.running;
        self.status.rate = lead.rate;
        (self.status.anchor, self.status.origin) = (lead.anchor, lead.origin);
        Ok(())
    }

    pub fn apply(&mut self, update: Update) {
        self.memories = update.memories;
        self.screens = update.screens;
        self.ferry.state().screens.clone_from(&self.screens);
        self.ferry.follow(update.groups, update.owners);
        if let Some(beat) = update.beat {
            self.ferry.beat(beat);
        }
        self.applying = Some(update.applied);
        self.told = Default::default();
    }

    pub fn account(&mut self) {
        if self.applying.is_some()
            && (self.status.fault.is_some()
                || self.run.is_some() && self.progress.tick.is_some() && !self.progress.pending)
        {
            let result = self.status.fault.clone().map_or(Ok(()), Err);
            let _ = self.applying.take().unwrap().try_send(result);
        }
        let Some(lender) = &self.lender else { return };
        let runs =
            self.applying.is_none() && self.status.fault.is_none() && self.progress.tick.is_some();
        if self
            .told
            .as_ref()
            .is_some_and(|(was, fault)| *was == runs && *fault == self.status.fault)
        {
            return;
        }
        self.told = Some((runs, self.status.fault.clone()));
        lender.report(|report| {
            report.runs = runs;
            report.groups = lender.groups();
            report.trouble.clone_from(&self.status.fault);
        });
    }

    pub fn heed(&mut self, live: &mut LiveGraph) -> Result<bool, String> {
        self.follow(live)?;
        if self.status.runs() && self.progress.next.is_some() && !self.ferry.renews() {
            return Ok(false);
        }
        self.advance(live, self.target(Instant::now()))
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
        devices.play(self.performs());
        let mut said = live.said();
        let status = &self.status;
        devices.tempo(&mut said, status.anchor, status.origin, status.rate);
        devices.say(said);
        if let Some(visit) = self.visit() {
            devices.visit(visit);
        }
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

    pub fn target(&self, now: Instant) -> Duration {
        let ready = self.status.runs()
            && self.progress.tick.is_some()
            && (self.progress.next.is_none() || self.due(now));
        let led = self.run.is_some() && (!self.status.running || self.progress.tick.is_none());
        Duration::from_secs_f64(if ready || led {
            self.status.wall(now)
        } else {
            self.progress.time
        })
    }

    pub fn pace(&self) -> Option<f64> {
        let ticks = self.status.runs() && !self.held && self.progress.next.is_some();
        ticks.then_some(self.status.rate)
    }

    pub fn sleep_until_next(&self, now: Instant) -> Option<Duration> {
        let next = self.progress.next.filter(|_| self.status.runs())?;
        Some(Duration::from_secs_f64(
            ((next - self.status.wall(now)) / self.status.rate).max(0.),
        ))
    }

    pub fn due(&self, now: Instant) -> bool {
        self.sleep_until_next(now)
            .is_some_and(|wait| wait.is_zero())
    }

    pub fn sleep_until_look(&self, now: Instant) -> Option<Duration> {
        if self.status.fault.is_some() {
            let since = now.saturating_duration_since(self.seen);
            return (self.rises && !self.held).then(|| AGAIN.saturating_sub(since));
        }
        if !self.held && !self.progress.pending && self.queued > 0 {
            return Some(Duration::ZERO);
        }
        let paused = !self.status.running;
        if self.held || !paused && self.progress.next.is_some() && !self.progress.pending {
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
        self.status.origin = position;
        self.measurement = (now, 0.);
        self.slow_since = None;
        self.status.slow = false;
        self.status.speed = if self.status.runs() {
            self.status.rate
        } else {
            0.
        };
    }

    fn pass_over(&mut self, time: Duration) {
        self.measurement.0 += time;
        if let Some(since) = &mut self.slow_since {
            *since += time;
        }
    }

    fn observe(&mut self, now: Instant, hz: u32, progress: Progress) {
        gemma::profiler::count("ticks", progress.steps as u64);
        self.walked
            .fetch_add(progress.steps as u64, Ordering::Relaxed);
        if progress.restarted {
            self.restart(now);
        }
        let previous = self.progress;
        if previous.pending && previous.next.is_none() {
            self.pass_over(now.saturating_duration_since(self.seen.max(self.measurement.0)));
        }
        self.pass_over(Duration::from_secs_f64(progress.drew / 1000.));
        self.progress = progress;
        self.seen = now;
        self.status.presents = progress.presents;
        self.status.position = progress.time;
        self.status.active = progress.active();
        if previous.tick.is_none() && progress.tick.is_some() {
            self.anchor(now, progress.time);
            return;
        }
        if !self.status.runs() || self.status.active != previous.active() {
            self.measurement = (now, 0.);
            self.status.slow = false;
            self.slow_since = None;
            return;
        }
        if progress.next.is_none() {
            return;
        }
        self.measurement.1 += progress.steps as f64 / f64::from(hz);
        let elapsed = now
            .saturating_duration_since(self.measurement.0)
            .as_secs_f64();
        if elapsed >= 0.25 {
            let rate = self.status.rate;
            let speed = self.measurement.1 / elapsed;
            self.status.speed = speed;
            self.measurement = (now, 0.);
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
        if let Some(command) = self.alone {
            eprintln!("gemma {command}: {error}");
        }
        self.seen = Instant::now();
        let error = trace::message(&error).to_owned();
        if self.status.fault.replace(error.clone()).is_none() {
            let last = self.status.fell.replace((self.seen, error));
            let steady = last.is_none_or(|(at, _)| self.seen.duration_since(at) >= STEADY);
            self.rises = self.alone.is_some() || steady;
        }
        self.speaker.rest();
        if let Some(devices) = &self.devices {
            devices.play(false);
        }
        self.anchor(Instant::now(), self.progress.time);
        self.tell();
    }

    pub fn restart(&mut self, now: Instant) {
        self.speaker.rest();
        self.devices.iter().for_each(Devices::rest);
        self.progress = Progress::default();
        self.queued = 0;
        self.status.fault = None;
        self.status.position = 0.;
        self.status.active = false;
        self.began = now;
        self.run = None;
        self.ferry.forgot();
        self.anchor(now, 0.);
    }

    pub fn shows_in(&self, now: Instant) -> Option<Duration> {
        let begun =
            (self.progress.pending || self.progress.tick.is_some()) && self.status.fault.is_none();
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
        let position = self.status.wall(now);
        let reset = matches!(
            command,
            Command::Reset | Command::Step | Command::Rehearse { .. }
        );
        if reset || matches!(command, Command::Pause) {
            self.speaker.rest();
        }
        match command {
            Command::Overflow => {
                return Err("Too many changes came at once.".into());
            }
            Command::Reset => {
                self.status.fell = None;
                live.reset().map_err(|e| e.to_string())?;
                self.restart(now);
                self.ferry.rerun();
            }
            Command::Rehearse { until, busy } => {
                self.status.running = false;
                live.perform(false).map_err(|e| e.to_string())?;
                live.reset().map_err(|e| e.to_string())?;
                self.restart(now);
                self.ferry.rerun();
                while !self.progress.reached && !self.progress.pending {
                    match live.rehearse_to(until, busy.as_deref()) {
                        Ok(progress) => self.observe(now, live.ticks(), progress),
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
                if self.progress.pending {
                    self.queued += 1;
                } else {
                    self.touch(live)?;
                    late = self.step(live, now)?;
                }
            }
        }
        self.anchor(now, if reset { self.progress.time } else { position });
        self.start(live, now)?;
        Ok(late)
    }

    fn again(&mut self, live: &mut LiveGraph, now: Instant) -> Result<(), String> {
        self.held = false;
        live.reset().map_err(|e| e.to_string())?;
        self.restart(now);
        self.start(live, now)
    }

    fn start(&mut self, live: &mut LiveGraph, now: Instant) -> Result<(), String> {
        let woken = live.perform(self.performs()).map_err(|e| e.to_string())?;
        if !self.progress.pending && self.progress.tick.is_none() {
            self.advance(live, Duration::ZERO)?;
        } else if woken {
            self.advance(live, self.target(now))?;
        }
        self.speak(live);
        self.tell();
        Ok(())
    }

    pub fn sleep(&mut self, live: &mut LiveGraph) {
        let now = Instant::now();
        self.anchor(now, self.status.wall(now));
        self.speaker.leave();
        let _ = live.perform(false);
        self.tend(live);
        self.tell();
    }

    pub fn wake(&mut self, live: &mut LiveGraph) {
        self.anchor(Instant::now(), self.status.origin);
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
            return self.again(live, now).map(|()| true);
        }
        self.touch(live)?;
        self.tick(live, target)
    }

    pub fn before_edit(&mut self, live: &mut LiveGraph, at: Instant) -> Result<bool, String> {
        if self.held || self.status.fault.is_some() {
            return Ok(false);
        }
        if !self.touch(live)?
            && !self.progress.tick_input
            && !self.progress.pending
            && self.progress.running == 0
            && self.queued == 0
            && !self.ferry.busy()
        {
            return Ok(false);
        }
        self.tick(live, self.target(at))
    }

    fn tick(&mut self, live: &mut LiveGraph, target: Duration) -> Result<bool, String> {
        let target = match self.run {
            Some(_) => self.target(Instant::now()),
            None if self.ferry.follows() => return Ok(false),
            None => target,
        };
        let dispatch = Instant::now();
        if !self.progress.pending && self.queued > 0 {
            self.queued -= 1;
            if let Some(message) = self.step(live, dispatch)? {
                self.status.fell = Some((dispatch, message));
            }
            return Ok(true);
        }
        self.speaker.listen(live);
        let progress = live.play_to(target);
        self.take_in(live, dispatch, progress)
    }

    fn step(&mut self, live: &mut LiveGraph, now: Instant) -> Result<Option<String>, String> {
        let progress = live.try_step();
        if let Err(Error::Late(why)) = progress {
            return Ok(Some(format!("No step was made. {}", trace::message(&why))));
        }
        self.take_in(live, now, progress)?;
        Ok(None)
    }

    fn take_in(
        &mut self,
        live: &mut LiveGraph,
        dispatch: Instant,
        progress: Result<Progress, Error>,
    ) -> Result<bool, String> {
        let progress = match progress {
            Err(Error::Late(why)) if self.progress.pending => {
                self.progress.pending = false;
                self.status.fell = Some((
                    dispatch,
                    format!("No step was made. {}", trace::message(&why)),
                ));
                return Ok(true);
            }
            Err(Error::Late(_)) => return Ok(false),
            progress => progress.map_err(|e| e.to_string())?,
        };
        self.observe(Instant::now(), live.ticks(), progress);
        if progress.restarted {
            self.devices.iter().for_each(Devices::rest);
        }
        let opened = progress.tick.is_some() && std::mem::take(&mut self.opening);
        if !self.opening {
            self.windows.opened();
        }
        if opened && (!settings::play_on_open() || live.listens().map_err(|e| e.to_string())?) {
            self.status.running = false;
            self.anchor(Instant::now(), progress.time);
        }
        let refresh = !self.status.running
            && progress.steps > 0
            && !progress.pending
            && progress.look == Some(0.);
        if (opened || progress.restarted)
            && live.perform(self.performs()).map_err(|e| e.to_string())?
            || refresh
        {
            let again = live.play_to(Duration::from_secs_f64(progress.time));
            self.observe(dispatch, live.ticks(), again.map_err(|e| e.to_string())?);
        }
        self.ferry.collect(live);
        if progress.steps > 0 && !progress.pending {
            self.ferry.stepped();
        }
        if !self.status.running && self.run.is_none() && self.progress.steps > 0 {
            self.anchor(dispatch, self.progress.time);
        }
        self.tell();
        self.speak(live);
        Ok(progress.steps > 0 || progress.io_changed)
    }

    pub fn play(&mut self, live: &mut LiveGraph, at: Instant) -> Result<bool, String> {
        if let Some(next) = self.progress.next.filter(|_| self.status.runs()) {
            let late = (self.status.wall(at) - next) / self.status.rate;
            let late = Duration::from_secs_f64(late.clamp(0., 60.));
            touch::beat_of(self.owner, touch::What::Tick(late));
        }
        self.advance(live, self.target(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use crate::shown::look;

    fn tick(time: f64, interval: f64) -> Progress {
        Progress {
            reached: true,
            time,
            next: Some(((time + interval) * 1e6).round() / 1e6),
            ..Default::default()
        }
    }

    #[test]
    fn a_step_begins_again_with_the_second() {
        let shown = [0.982333, 0.999, 1.015667].map(|position| {
            let status = Status {
                position,
                ..Status::default()
            };
            (status.second(), status.step(60))
        });
        assert_eq!(shown, [(0, 58), (0, 59), (1, 0)]);
        for hz in [60, 120, 240, 1000] {
            for tick in 0..3 * hz {
                let position = f64::from(tick) / f64::from(hz);
                let status = Status {
                    position,
                    ..Status::default()
                };
                assert_eq!(status.step(hz), tick % hz);
            }
        }
    }

    #[test]
    fn the_clock_starts_over_after_a_fault_but_a_second_one_soon_stops_it() {
        let start = Instant::now();
        for running in [true, false] {
            let mut clock = Playback::new(start);
            clock.status.running = running;
            for (first, alone) in [(true, None), (false, None), (false, Some("play"))] {
                clock.alone = alone;
                clock.observe(start, 100, tick(0., 0.01));
                clock.fault("Broken".into());
                let later = Instant::now() + AGAIN;
                assert!(!clock.due(later) && clock.target(later).is_zero());
                assert_eq!(clock.shows_in(later), None);
                let wait = (first || alone.is_some()).then_some(Duration::ZERO);
                assert_eq!(clock.sleep_until_look(later), wait);
                assert_ne!(clock.sleep_until_look(start), Some(Duration::ZERO));
                clock.restart(later);
                clock.observe(later, 100, tick(0., 0.01));
                assert_eq!(clock.sleep_until_next(later).is_some(), running);
                assert!(clock.status.fell.is_some());
            }
        }
    }

    #[test]
    fn a_window_keeps_its_picture_until_all_is_loaded_or_a_second_has_passed() {
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.restart(start);
        assert_eq!(clock.shows_in(start), None);
        let running = |running| Progress {
            running,
            tick: Some(0),
            ..tick(0., 0.01)
        };
        clock.observe(start, 100, running(1));
        assert_eq!(clock.shows_in(start), Some(AGAIN));
        assert_eq!(clock.shows_in(start + AGAIN), Some(Duration::ZERO));
        clock.observe(start, 100, running(0));
        assert_eq!(clock.shows_in(start), Some(Duration::ZERO));
    }

    #[test]
    fn the_shown_time_goes_on_while_nothing_happens() {
        let start = Instant::now();
        let mut status = Playback::new(start).status;
        status.rate = 2.;
        let mut now = start + Duration::from_millis(1);
        for shown in ["0:00", "0:01", "0:02", "0:03"] {
            assert_eq!(status.time(now), shown);
            now += status.next_time(now).unwrap() + Duration::from_micros(1);
        }
        assert!(now < start + Duration::from_millis(2001));
        status.active = true;
        assert_eq!(status.time(now), "0:00");
        (status.running, status.position) = (false, 7718.9999999);
        assert_eq!(status.time(now), "2:08:39");
    }

    #[test]
    fn the_first_wait_is_free_then_each_late_start_counts_once() {
        let start = Instant::now();
        let mut clock = Playback::new(start);
        let ready = start + Duration::from_secs(10);
        clock.observe(
            ready,
            100,
            Progress {
                tick: Some(0),
                ..tick(0., 0.01)
            },
        );
        assert_eq!(clock.target(ready), Duration::ZERO);
        let next = ready + Duration::from_millis(50);
        assert_eq!(clock.target(next), Duration::from_millis(50));
        clock.observe(
            next,
            100,
            Progress {
                tick: Some(1),
                steps: 1,
                ..tick(0.05, 0.01)
            },
        );
        assert_eq!(
            clock.sleep_until_next(next),
            Some(Duration::from_millis(10))
        );
        for i in 1..20 {
            clock.observe(
                next + Duration::from_millis(i * 250),
                100,
                Progress {
                    tick: Some(i + 1),
                    steps: 1,
                    ..tick(0.05 + i as f64 / 4., 0.01)
                },
            );
        }
        assert!(clock.status.slow);
    }

    #[test]
    fn waiting_for_a_node_counts_towards_time_but_not_load() {
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.observe(
            start,
            100,
            Progress {
                tick: Some(0),
                ..tick(0., 0.01)
            },
        );
        for i in 1..=50 {
            let time = i * 130;
            let now = start + Duration::from_millis(time);
            clock.observe(
                now - Duration::from_millis(120),
                100,
                Progress {
                    pending: true,
                    next: None,
                    ..clock.progress
                },
            );
            clock.observe(
                now,
                100,
                Progress {
                    tick: Some(i),
                    steps: 1,
                    ..tick(time as f64 / 1000., 0.01)
                },
            );
            assert!(!clock.status.slow);
        }
        assert_eq!(clock.status.position, 6.5);
        assert!((clock.status.speed - 1.).abs() < 1e-6);
    }

    #[test]
    fn intentional_slow_motion_and_pauses_do_not_warn() {
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.status.rate = 0.25;
        clock.anchor(start, 0.);
        for i in 1..=12 {
            let time = i as f64 / 4.;
            let now = start + Duration::from_secs(i);
            clock.observe(
                now,
                8,
                Progress {
                    time,
                    next: Some(time + 0.125),
                    steps: 2,
                    tick: Some(i * 2),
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
    async fn stepping_through_a_tap_shows_the_released_button_immediately() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .fixture(
                "button",
                r#"export default class {
                    pressed = false;
                    static test = 'fields pressed:boolean; in pressed; out on:boolean';
                    execute({ pressed }) { return { on: pressed }; }
                    display(_, result) { return gp.text(Number(result?.on)); }
                }"#,
            )
            .unwrap();
        let mut graph: gemma::Graph =
            serde_json::from_str(r#"{"nodes":{"b":{"kind":"button"}}}"#).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.command(&mut live, Command::Pause, start).unwrap();
        for pressed in [true, false] {
            graph.nodes[0]
                .config
                .insert("pressed".into(), pressed.into());
            live.update(&graph).unwrap();
            clock.advance(&mut live, Duration::ZERO).unwrap();
        }
        clock.command(&mut live, Command::Step, start).unwrap();
        assert_eq!(clock.progress.tick, Some(1));
        assert_eq!(clock.sleep_until_look(Instant::now()), None);
        let shown = look(&mut live, &["b".into()], None);
        assert_eq!(shown.displays["b"]["card"]["root"]["text"], "0");
    }

    #[tokio::test]
    async fn pause_step_reset_and_resume_use_the_graph_rate() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .fixture(
                "tick",
                r#"export default class {
                    n = 0;
                    static test = 'out n:number';
                    execute() { performance.now(); return { n: ++this.n }; }
                }"#,
            )
            .unwrap();
        let graph =
            serde_json::from_str(r#"{"ticks":2000,"nodes":{"t":{"kind":"tick"}}}"#).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let start = Instant::now();
        let mut clock = Playback::new(start);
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
        assert_eq!(target, Duration::from_secs(20));
        clock.advance(&mut live, target).unwrap();
        assert_eq!(clock.progress.steps, 1);
        assert_eq!(clock.progress.tick, Some(1));
        assert_eq!(clock.progress.next, Some(20.0005));
        clock.command(&mut live, Command::Reset, start).unwrap();
        assert_eq!(clock.progress.time, 0.);
    }

    #[tokio::test]
    async fn a_rehearsal_waits_for_work_in_the_background_or_for_the_first_report_of_one_node() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .fixture(
                "slow",
                "import { report } from '@gemma/core/internal.ts';
                export default class {
                    n = 1;
                    static test = 'fields n:number; in n; out n:number';
                    async execute({ n }) {
                        await Bun.sleep(30);
                        report({done:n});
                        if (n === 0) await Promise.withResolvers().promise;
                        await Bun.sleep(30);
                        return { n: n === null ? null : n + 1 };
                    } }",
            )
            .unwrap();
        let graph = r#"{
            "ticks":1000,
            "nodes":{
                "a":{"kind":"slow"},
                "b":{"kind":"slow","inputs":{"n":"a.n"}}
            }
        }"#;
        let mut live = engine.live(&serde_json::from_str(graph).unwrap()).unwrap();
        let mut clock = Playback::held(Instant::now());
        assert!(!clock.advance(&mut live, Duration::ZERO).unwrap());
        assert!(live.settle(Duration::ZERO).unwrap());
        for ms in [0, 2, 90] {
            let until = Duration::from_millis(ms);
            let rehearse = Command::Rehearse { until, busy: None };
            clock.command(&mut live, rehearse, Instant::now()).unwrap();
            assert_eq!(clock.progress.tick, Some(ms));
            live.refresh_at(&["b".into()], until).unwrap();
            assert_eq!(live.results()["b"]["n"], serde_json::json!(3));
        }
        live.update(
            &serde_json::from_str(r#"{"nodes":{"c":{"kind":"slow","values":{"n":0}}}}"#).unwrap(),
        )
        .unwrap();
        let rehearse = Command::Rehearse {
            until: Duration::ZERO,
            busy: Some("c".into()),
        };
        clock.command(&mut live, rehearse, Instant::now()).unwrap();
        assert!(clock.progress.pending && clock.progress.tick.is_none());
        let frame = look(&mut live, &["c".into()], None);
        assert_eq!(frame.displays["c"]["busy"], true);
    }

    #[tokio::test]
    async fn live_ticks_use_elapsed_time_and_take_edits_in_between() {
        let mut engine = gemma::Engine::new().unwrap();
        engine
            .fixture(
                "log",
                r#"export default class {
                    level = 0;
                    log = [];
                    static test = 'fields level:number; in level; out log:vector2[]';
                    execute({ level }) {
                        this.log.push([performance.now(), level]);
                        return { log: [...this.log] };
                    }
                }"#,
            )
            .unwrap();
        let mut graph: gemma::Graph =
            serde_json::from_str(r#"{"ticks":1000,"nodes":{"t":{"kind":"log"}}}"#).unwrap();
        let mut live = engine.live(&graph).unwrap();
        let start = Instant::now();
        let mut clock = Playback::new(start);
        clock.advance(&mut live, Duration::ZERO).unwrap();
        clock.anchor(start, 0.);
        let edit = start + Duration::from_micros(3500);
        assert!(clock.play(&mut live, edit).unwrap());
        assert_eq!(clock.progress.tick, Some(1));
        assert_eq!(clock.progress.steps, 1);
        graph.nodes[0].config.insert("level".into(), 1.into());
        live.update(&graph).unwrap();
        clock.anchor(start, 0.);
        assert!(
            clock
                .play(&mut live, start + Duration::from_secs(5))
                .unwrap()
        );
        assert_eq!(clock.progress.tick, Some(2));
        let shown = look(&mut live, &["t".into()], None);
        assert!(shown.errors.is_empty());
        live.refresh_at(&["t".into()], Duration::from_secs(5))
            .unwrap();
        let log = live.results()["t"]["log"].as_array().unwrap();
        assert_eq!(
            log,
            serde_json::json!([[0, 0], [3.5, 0], [5000, 1]])
                .as_array()
                .unwrap()
        );
    }
}
