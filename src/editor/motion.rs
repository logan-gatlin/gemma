use gpui::{Bounds, Pixels, point, size};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const QUICK: u64 = 140;
pub const MOVE: u64 = 240;
pub const TRAVEL: u64 = 300;

static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn enabled() -> bool {
    !REDUCED.load(Ordering::Relaxed)
}

pub fn span(milliseconds: u64) -> Duration {
    if !enabled() {
        Duration::ZERO
    } else {
        Duration::from_millis(milliseconds)
    }
}

pub fn ask(cx: &gpui::App) {
    if let Some(choice) = std::env::var_os("GEMMA_REDUCE_MOTION") {
        REDUCED.store(choice != "0", Ordering::Relaxed);
        return;
    }
    #[cfg(target_os = "linux")]
    cx.background_executor()
        .spawn(async {
            if still_desktop().await.unwrap_or(false) {
                REDUCED.store(true, Ordering::Relaxed);
            }
        })
        .detach();
    #[cfg(not(target_os = "linux"))]
    let _ = cx;
}

#[cfg(target_os = "linux")]
async fn still_desktop() -> ashpd::Result<bool> {
    let settings = ashpd::desktop::settings::Settings::new().await?;
    let animated = settings.read::<bool>("org.gnome.desktop.interface", "enable-animations");
    animated.await.map(|animated| !animated)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub at: f32,
    pace: f32,
}

impl Spring {
    pub const FIRST: f32 = 0.008;

    pub fn rest(at: f32) -> Self {
        Self { at, pace: 0. }
    }

    pub fn go(&mut self, goal: f32, (stiff, damp): (f32, f32), passed: f32) -> bool {
        const STEP: f32 = 0.004;
        for _ in 0..(passed.min(0.1) / STEP).round() as usize {
            self.pace += ((goal - self.at) * stiff - self.pace * damp) * STEP;
            self.at += self.pace * STEP;
        }
        let rests = (goal - self.at).abs() < 0.002 && self.pace.abs() < 0.05;
        if rests {
            *self = Self::rest(goal);
        }
        rests
    }
}

fn settle(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

#[derive(Clone, Copy, Debug)]
pub struct Slide {
    from: f32,
    to: f32,
    start: Instant,
    span: Duration,
}

impl Slide {
    pub fn rest(at: f32) -> Self {
        Self {
            from: at,
            to: at,
            start: Instant::now(),
            span: Duration::ZERO,
        }
    }

    pub fn new(from: f32, to: f32, span: Duration, now: Instant) -> Self {
        Self {
            from,
            to,
            start: now,
            span,
        }
    }

    pub fn linear(&self, now: Instant) -> f32 {
        self.from + (self.to - self.from) * self.progress(now)
    }

    pub fn progress(&self, now: Instant) -> f32 {
        if self.span.is_zero() {
            return 1.;
        }
        let passed = now.saturating_duration_since(self.start);
        (passed.as_secs_f32() / self.span.as_secs_f32()).min(1.)
    }

    pub fn at(&self, now: Instant) -> f32 {
        match self.progress(now) {
            1. => self.to,
            t => self.from + (self.to - self.from) * settle(t),
        }
    }

    pub fn end(&self) -> f32 {
        self.to
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.progress(now) < 1.
    }

    pub fn wait(&mut self, time: Duration) {
        self.start += time;
    }

    pub fn go(&mut self, to: f32, span: Duration, now: Instant) {
        if self.to != to {
            *self = Self::new(self.at(now), to, span, now);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Chase {
    from: f32,
    pace: f32,
    to: f32,
    haste: f32,
    start: Instant,
}

impl Chase {
    pub fn new(from: f32, haste: f32, now: Instant) -> Self {
        Self {
            from,
            pace: 0.,
            to: from,
            haste,
            start: now,
        }
    }

    pub fn go(&mut self, to: f32, now: Instant) {
        let (from, pace) = self.state(now);
        *self = Self {
            from,
            pace,
            to,
            start: now,
            ..*self
        };
    }

    fn state(&self, now: Instant) -> (f32, f32) {
        let passed = now.saturating_duration_since(self.start).as_secs_f32();
        let far = self.from - self.to;
        let push = self.pace + self.haste * far;
        let left = far + push * passed;
        let fade = (-self.haste * passed).exp();
        (self.to + left * fade, (push - self.haste * left) * fade)
    }

    pub fn at(&self, now: Instant) -> Option<f32> {
        let (at, pace) = self.state(now);
        ((at - self.to).abs() > 5e-5 || pace.abs() > 5e-3).then_some(at)
    }

    pub fn end(&self) -> f32 {
        self.to
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub time: Instant,
    pub step: Duration,
    drawn: Option<Instant>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            time: Instant::now(),
            step: Duration::ZERO,
            drawn: None,
        }
    }
}

impl Clock {
    const SLOWEST: Duration = Duration::from_millis(34);

    pub fn tick(&mut self, now: Instant, moves: bool) {
        let last = self.drawn.replace(now).unwrap_or(now);
        self.step = if moves {
            now.duration_since(last).min(Self::SLOWEST)
        } else {
            Duration::ZERO
        };
        self.time += self.step;
    }

    pub fn stop(&mut self) {
        self.drawn = None;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: f32,
    pace: f32,
    to: f32,
    start: Instant,
    span: f32,
}

impl Glide {
    const HASTE: f32 = 6.4;

    pub fn rest(at: f32) -> Self {
        Self {
            from: at,
            pace: 0.,
            to: at,
            start: Instant::now(),
            span: 0.,
        }
    }

    fn state(&self, now: Instant) -> (f32, f32) {
        let passed = now.saturating_duration_since(self.start).as_secs_f32();
        if passed >= self.span {
            return (self.to, 0.);
        }
        let part = passed / self.span;
        if part <= 0. {
            return (self.from, self.pace);
        }
        let haste = Self::HASTE;
        let far = self.from - self.to;
        let push = self.pace * self.span + haste * far;
        let (left, fade) = (far + push * part, (-haste * part).exp());
        let last = (far + push) * (-haste).exp();
        let pace = fade * (push - haste * left) - 3. * last * part * part;
        (
            self.to + left * fade - last * part.powi(3),
            pace / self.span,
        )
    }

    pub fn go(&mut self, to: f32, span: f32, wait: f32, now: Instant) {
        const STILL: f32 = 20.;
        let (from, pace) = self.state(now);
        let wait = if pace.abs() > STILL { 0. } else { wait };
        *self = Self {
            from,
            pace,
            to,
            start: now + Duration::from_secs_f32(wait / 1000.),
            span: span / 1000.,
        };
    }

    pub fn beside(self, by: f32) -> Self {
        Self {
            from: self.from + by,
            to: self.to + by,
            ..self
        }
    }

    pub fn at(&self, now: Instant) -> f32 {
        self.state(now).0
    }

    pub fn end(&self) -> f32 {
        self.to
    }

    pub fn moving(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.start).as_secs_f32() < self.span
    }
}

pub fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    if t >= 1. {
        return b;
    }
    let mix = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(mix(a.origin.x, b.origin.x), mix(a.origin.y, b.origin.y)),
        size(
            mix(a.size.width, b.size.width),
            mix(a.size.height, b.size.height),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_turns_round_where_it_is_and_reaches_its_end() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let span = Duration::from_millis(200);
        let mut slide = Slide::rest(0.);
        assert!(!slide.moving(start));
        slide.go(1., span, at(0));
        slide.go(1., span, at(50));
        let half = slide.at(at(100));
        assert!(half > 0.8 && half < 1.);
        slide.go(0., span, at(100));
        assert!((slide.at(at(100)) - half).abs() < 1e-6);
        assert!(slide.at(at(150)) < half);
        assert!(slide.moving(at(299)));
        assert!(!slide.moving(at(300)));
        assert_eq!(slide.at(at(300)), 0.);
        assert_eq!(slide.end(), 0.);
        slide.go(1., Duration::ZERO, at(400));
        assert_eq!(slide.at(at(400)), 1.);
    }

    #[test]
    fn a_glide_turns_round_with_its_speed_and_lands() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut glide = Glide::rest(0.);
        glide.go(100., 480., 0., at(0));
        assert!((glide.at(at(120)) - 47.5).abs() < 0.5);
        let (place, pace) = glide.state(at(120));
        glide.go(0., 480., 100., at(120));
        let (same, still) = glide.state(at(120));
        assert!((same - place).abs() < 1e-3 && (still - pace).abs() < 1.);
        assert!(glide.at(at(130)) > place && glide.at(at(400)) < 10.);
        assert!(glide.moving(at(599)) && !glide.moving(at(601)));
        assert_eq!((glide.at(at(601)), glide.end()), (0., 0.));
    }

    #[test]
    fn a_chase_takes_in_new_goals_without_a_jolt_or_going_too_far() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut chase = Chase::new(0., 50., start);
        let (mut last, mut fastest) = (0., 0_f32);
        for ms in 0..500 {
            if ms < 200 && ms % 40 == 0 {
                let (place, pace) = chase.state(at(ms));
                chase.go(chase.end() + 1., at(ms));
                let (still, same) = chase.state(at(ms));
                assert!((still - place).abs() < 1e-5 && (same - pace).abs() < 1e-3);
            }
            let here = chase.at(at(ms + 1)).unwrap_or(chase.end());
            assert!(here >= last && here <= chase.end());
            fastest = fastest.max(here - last);
            last = here;
        }
        assert_eq!((last, chase.at(at(500))), (5., None));
        assert!(fastest < 0.04, "{fastest}");
        chase.go(6., at(600));
        assert!(chase.at(at(700)).is_some_and(|at| at > 5.95));
    }
}
