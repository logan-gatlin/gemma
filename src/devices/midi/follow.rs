use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const TICKS: u64 = 24;
const WINDOW: usize = 24;

#[derive(Default)]
pub struct Stamps(Option<(u64, Instant)>);

impl Stamps {
    pub fn read(&mut self, stamp: u64, now: Instant) -> Instant {
        let at = self
            .0
            .and_then(|(old, at)| at.checked_add(Duration::from_micros(stamp.checked_sub(old)?)))
            .unwrap_or(now)
            .min(now);
        self.0 = (stamp != 0).then_some((stamp, at));
        at
    }
}

#[derive(Default)]
pub struct Follow {
    times: VecDeque<(Instant, u64)>,
    group: u64,
    interval: f64,
    lag: f64,
    center: f64,
    spread: f64,
    pending: Option<(Instant, u64)>,
    uneven: Option<Instant>,
    tick: u64,
    beat: u64,
    parked: Option<f64>,
    stopped: bool,
    shown: f64,
    origin: Option<Instant>,
    events: VecDeque<Value>,
}

impl Follow {
    fn lost(&self, now: Instant) -> bool {
        self.times.back().is_some_and(|&(at, _)| {
            now.duration_since(at).as_secs_f64() > (self.interval * self.group as f64 * 3.).max(0.2)
        })
    }

    fn position(&self, now: Instant) -> f64 {
        if let Some(at) = self.parked {
            return at;
        }
        let Some(&(last, _)) = self.times.back() else {
            return 0.;
        };
        let since = now.duration_since(last).as_secs_f64() + self.lag;
        let phase = if self.interval > 0. {
            (since / self.interval).min(self.group as f64 + 0.75)
        } else {
            0.
        };
        (self.tick as f64 + phase).max(self.shown)
    }

    fn event(&mut self, kind: &str, now: Instant, position: f64, pulse: bool) {
        let at = now
            .duration_since(*self.origin.get_or_insert(now))
            .as_secs_f64();
        if self.events.len() >= 4096 {
            self.events.pop_front();
            self.uneven = Some(now);
        }
        self.events.push_back(
            json!({"kind":kind, "at":at, "beats":position / TICKS as f64, "pulse":pulse}),
        );
    }

    fn pulses(&mut self, now: Instant) {
        if self.parked.is_some() || self.group == 0 {
            return;
        }
        let through = (self.position(now) as u64).min(self.tick + self.group - 1);
        while self.beat <= through {
            let offset = (self.beat as f64 - self.tick as f64) * self.interval;
            let start = self.times.back().unwrap().0;
            let at = if offset < 0. {
                start
                    .checked_sub(Duration::from_secs_f64(-offset))
                    .unwrap_or(start)
            } else {
                start + Duration::from_secs_f64(offset)
            };
            self.event("Beat", at.min(now), self.beat as f64, true);
            self.beat += TICKS;
        }
    }

    fn jump(&mut self, kind: &str, tick: u64, now: Instant) {
        self.tick = tick;
        self.beat = (tick / TICKS + 1) * TICKS;
        self.shown = tick as f64;
        self.parked = Some(self.shown);
        self.event(kind, now, self.shown, tick.is_multiple_of(TICKS));
    }

    pub fn hear(&mut self, message: &[u8], now: Instant) {
        if message == [0xf8] {
            self.clock(now);
            return;
        }
        if !matches!(message, [0xfa..=0xfc] | [0xf2, 0..=127, 0..=127]) {
            return;
        }
        self.resolve(None);
        self.pulses(now);
        match *message {
            [0xfa] => {
                self.stopped = false;
                self.jump("Start", 0, now);
            }
            [0xfb] => {
                self.stopped = false;
                self.event("Continue", now, self.position(now), false);
            }
            [0xfc] => {
                if self.parked.is_none() {
                    self.parked = Some(self.position(now));
                    self.tick += self.group;
                }
                self.stopped = true;
                self.event("Stop", now, self.position(now), false);
            }
            [0xf2, low, high] => {
                self.jump("Jump", (u64::from(high) * 128 + u64::from(low)) * 6, now)
            }
            _ => {}
        }
    }

    fn resolve(&mut self, next: Option<Instant>) {
        if let Some((at, group)) = self.pending.take() {
            let back = next.is_some_and(|next| {
                let total = self.error(next) - group as f64;
                (total - 1.).abs() < 0.5 && (total + self.error(at)) > 1.45
            });
            if !back {
                self.uneven = Some(at);
            }
            self.accept(at, self.group + u64::from(back));
            self.group = group;
        }
    }

    fn error(&self, now: Instant) -> f64 {
        let gap = now
            .duration_since(self.times.back().unwrap().0)
            .as_secs_f64();
        (gap + self.center) / self.interval - self.group as f64
    }

    fn clock(&mut self, now: Instant) {
        if let Some((at, count)) = &mut self.pending {
            if now.duration_since(*at).as_micros() <= 100 {
                *count += 1;
                return;
            }
            self.resolve(Some(now));
        }
        let mut advance = self.group;
        if let Some(&(last, _)) = self.times.back() {
            let gap = now.duration_since(last).as_secs_f64();
            let known = self.times.len() >= 8 && self.interval > 0.;
            if gap <= 0.0001 || known && self.spread < 0.25 && gap < self.interval * 0.1 {
                if self.parked.is_none() || self.stopped {
                    self.group += 1;
                    return;
                }
                self.times.clear();
                self.lag = 0.;
            } else if self.lost(now) {
                self.times.clear();
                self.lag = 0.;
            } else if known {
                let error = self.error(now);
                if self.spread < 0.65 && (error - 1.).abs() <= (0.15 + self.spread * 0.8).min(0.5) {
                    self.pending = Some((now, 1));
                    return;
                }
                if advance > 1 && (error + 1.).abs() < 0.65 {
                    advance -= 1;
                } else if error.abs() > 0.65 {
                    self.uneven = Some(now);
                }
            }
        }
        self.accept(now, advance);
    }

    fn accept(&mut self, now: Instant, advance: u64) {
        let serial = self.times.back().map_or(0, |&(_, i)| i + advance);
        if self.times.len() == WINDOW {
            self.times.pop_front();
        }
        self.times.push_back((now, serial));
        self.fit(now, serial);
        self.group = 1;
        if !self.stopped {
            if self.parked.take().is_none() {
                self.tick += advance;
            }
            self.pulses(now);
        }
    }

    fn fit(&mut self, now: Instant, serial: u64) {
        let n = self.times.len();
        if n < 2 {
            return;
        }
        let mut age = [0.; WINDOW];
        let mut ticks = [0.; WINDOW];
        for (i, &(t, index)) in self.times.iter().rev().enumerate() {
            age[i] = now.duration_since(t).as_secs_f64();
            ticks[i] = (serial - index) as f64;
        }
        let n = if n > 8 && (age[4] - self.interval * ticks[4]).abs() > 0.012 {
            self.times.drain(..n - 3);
            3
        } else {
            n
        };
        let half = n / 2;
        let mut slopes = [0.; WINDOW / 2];
        for i in 0..half {
            let j = n - half + i;
            slopes[i] = (age[j] - age[i]) / (ticks[j] - ticks[i]);
        }
        slopes[..half].sort_unstable_by(f64::total_cmp);
        let interval = (slopes[(half - 1) / 2] + slopes[half / 2]) / 2.;
        if !(0.002..=1.).contains(&interval) {
            return;
        }
        let gain = if n == WINDOW { 0.12 } else { 1. };
        self.interval += (interval - self.interval) * gain;
        let elapsed = age[1] - self.interval * ticks[1];
        let predicted = self.lag + elapsed;
        for (i, t) in age[..n].iter_mut().enumerate() {
            *t -= ticks[i] * self.interval;
        }
        age[..n].sort_unstable_by(f64::total_cmp);
        self.spread = (age[n - 1] - age[0]) / self.interval;
        self.center += elapsed;
        self.center += (age[..n].iter().sum::<f64>() / n as f64 - self.center) * gain;
        let lag = age[n - 1 - usize::from(n >= 6)];
        self.lag = (predicted + (lag - predicted) * gain).clamp(0., self.interval);
    }

    pub fn sample(&mut self, now: Instant) -> Value {
        let state = if self.stopped {
            "Stopped"
        } else if self.lost(now) {
            "Held"
        } else if self.times.is_empty() || self.parked.is_some() {
            "Waiting"
        } else if self.pending.is_some()
            || self
                .uneven
                .is_some_and(|at| now.duration_since(at) < Duration::from_secs(1))
        {
            "Uneven"
        } else {
            "Playing"
        };
        self.shown = self.position(now);
        self.pulses(now);
        let duration = (self.interval > 0.).then_some(self.interval * TICKS as f64);
        let events = std::mem::take(&mut self.events);
        json!({"beats": self.shown / TICKS as f64, "duration": duration, "state": state, "events":events})
    }
}

#[test]
fn clock_transport_takes_effect_between_pulses() {
    let mut clock = Follow::default();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    clock.hear(&[0xfa], start);
    for i in 0..=24 {
        clock.hear(&[0xf8], at(i * 20));
    }
    let events = clock.sample(at(480))["events"].clone();
    assert_eq!(events.as_array().unwrap().len(), 2);
    assert_eq!(events[0]["kind"], "Start");
    assert_eq!(events[1]["kind"], "Beat");
    assert_eq!(events[1]["at"], 0.48);
    let beats = |clock: &mut Follow, ms| clock.sample(at(ms))["beats"].as_f64().unwrap();
    assert_eq!(beats(&mut clock, 490), 24.5 / 24.);
    clock.hear(&[0xfc], at(490));
    clock.hear(&[0xf8], at(500));
    assert_eq!(beats(&mut clock, 510), 24.5 / 24.);
    clock.hear(&[0xf2, 1, 1], at(512));
    assert_eq!(beats(&mut clock, 515), 32.25);
    clock.hear(&[0xfb], at(518));
    clock.hear(&[0xf8], at(520));
    assert_eq!(beats(&mut clock, 530), 32.25 + 0.5 / 24.);
    assert_eq!(clock.sample(at(800))["state"], "Held");
    assert_eq!(beats(&mut clock, 800), beats(&mut clock, 900));
    clock.hear(&[0xfa], at(901));
    assert_eq!(beats(&mut clock, 901), 0.);
    clock.hear(&[0xfa], at(902));
    clock.hear(&[0xfc], at(903));
    clock.hear(&[0xf2, 9, 0], at(904));
    clock.hear(&[0xfb], at(905));
    clock.hear(&[0xf8], at(906));
    clock.hear(&[0xf2, 12, 0], at(907));
    clock.hear(&[0xf8], at(908));
    let sample = clock.sample(at(909));
    let events = sample["events"].as_array().unwrap();
    let kinds: Vec<_> = events
        .iter()
        .map(|event| event["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["Start", "Stop", "Jump", "Continue", "Jump"]);
    let pulses: Vec<_> = events
        .iter()
        .filter(|event| event["pulse"] == true)
        .map(|event| event["beats"].as_f64().unwrap())
        .collect();
    assert_eq!(pulses, [0., 3.]);
    assert_eq!(clock.sample(at(910))["events"], json!([]));
}

#[test]
fn bundles_and_a_missing_or_repeated_tick_keep_the_downbeat() {
    let start = Instant::now();
    for (size, copies) in [(1, 0), (1, 2), (4, 1), (6, 1)] {
        let mut clock = Follow::default();
        for tick in 0..=192 {
            let at = start + Duration::from_millis(tick / size * size * 20);
            for _ in 0..if tick == 170 { copies } else { 1 } {
                clock.hear(&[0xf8], at);
            }
        }
        let sample = clock.sample(start + Duration::from_millis(3840));
        assert!((sample["beats"].as_f64().unwrap() - 8.).abs() < 1e-9);
        assert!((sample["duration"].as_f64().unwrap() - 0.48).abs() < 1e-9);
        assert_eq!(sample["events"].as_array().unwrap().len(), 9);
    }
}
