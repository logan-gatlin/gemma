mod ease;
use crate::settings::{self, Animations};
pub use ease::ease;
use gpui::{Bounds, Pixels, point, size};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const QUICK: Duration = Duration::from_millis(140);
pub const MOVE: Duration = Duration::from_millis(240);
pub const TRAVEL: Duration = Duration::from_millis(300);
pub const NOTCH: Duration = Duration::from_millis(128);

static REDUCED: AtomicBool = AtomicBool::new(false);
static STILL: AtomicBool = AtomicBool::new(false);

thread_local! {
    static OFFSCREEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn offscreen<T>(work: impl FnOnce() -> T) -> T {
    let before = OFFSCREEN.replace(true);
    let done = work();
    OFFSCREEN.set(before);
    done
}

pub fn enabled() -> bool {
    !OFFSCREEN.get()
        && !STILL.load(Ordering::Relaxed)
        && match settings::animations() {
            Animations::System => !REDUCED.load(Ordering::Relaxed),
            Animations::Full => true,
            Animations::Reduced => false,
        }
}

pub fn reduce() {
    STILL.store(true, Ordering::Relaxed);
}

pub fn span(milliseconds: u64) -> Duration {
    if !enabled() {
        Duration::ZERO
    } else {
        Duration::from_millis(milliseconds)
    }
}

pub fn ask(cx: &gpui::App) {
    cx.background_executor()
        .spawn(async { REDUCED.store(still_desktop().await, Ordering::Relaxed) })
        .detach();
}

#[cfg(target_os = "linux")]
async fn still_desktop() -> bool {
    let Ok(system) = ashpd::desktop::settings::Settings::new().await else {
        return false;
    };
    let wished = system.read::<u32>("org.freedesktop.appearance", "reduced-motion");
    let gnome = system.read::<bool>("org.gnome.desktop.interface", "enable-animations");
    let plasma = system.read::<String>("org.kde.kdeglobals.KDE", "AnimationDurationFactor");
    wished.await.is_ok_and(|wish| wish == 1)
        || gnome.await.is_ok_and(|animated| !animated)
        || plasma.await.is_ok_and(|factor| factor.parse() == Ok(0.))
}

#[cfg(target_os = "macos")]
async fn still_desktop() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(windows)]
async fn still_desktop() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animated = 1;
    let asked = unsafe {
        let answer = std::ptr::from_mut(&mut animated).cast();
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, answer, 0)
    };
    asked != 0 && animated == 0_i32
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

#[derive(Clone, Copy, Debug)]
pub struct Slide(Glide);

impl Slide {
    pub fn rest(shown: bool) -> Self {
        Self(Glide::rest(f32::from(shown)))
    }

    pub fn appear(span: Duration, now: Instant) -> Self {
        Self(Glide::coast(0., 1., span, now))
    }

    pub fn linear(&self, now: Instant) -> f32 {
        self.0.linear(now)
    }

    pub fn at(&self, now: Instant) -> f32 {
        self.0.at(now)
    }

    pub fn visible(&self, now: Instant) -> bool {
        self.0.end() > 0. || self.moving(now)
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.0.moving(now)
    }

    pub fn show(&mut self, shown: bool, span: Duration, now: Instant) {
        self.0.coast_to(f32::from(shown), span, now);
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

    fn elapsed(&self, now: Instant) -> Duration {
        now.duration_since(self.drawn.unwrap_or(now))
            .min(Self::SLOWEST)
    }

    pub fn now(&self) -> Instant {
        self.time + self.elapsed(Instant::now())
    }

    pub fn tick(&mut self, now: Instant, moves: bool) {
        self.step = if moves {
            self.elapsed(now)
        } else {
            Duration::ZERO
        };
        self.drawn = Some(now);
        self.time += self.step;
    }

    pub fn stop(&mut self) {
        self.drawn = None;
    }
}

#[derive(Clone, Copy, Debug)]
enum Curve {
    Damped(f32),
    Coast,
}

#[derive(Clone, Copy, Debug)]
pub struct Glide {
    from: f32,
    to: f32,
    start: Instant,
    span: Duration,
    curve: Curve,
}

impl Glide {
    const HASTE: f32 = 6.4;

    pub fn rest(at: f32) -> Self {
        Self {
            from: at,
            to: at,
            start: Instant::now(),
            span: Duration::ZERO,
            curve: Curve::Damped(0.),
        }
    }

    pub fn coast(from: f32, to: f32, span: Duration, now: Instant) -> Self {
        Self {
            from,
            to,
            start: now,
            span: if enabled() { span } else { Duration::ZERO },
            curve: Curve::Coast,
        }
    }

    pub fn travel(now: Instant) -> Self {
        Self::coast(0., 1., TRAVEL, now)
    }

    fn progress(&self, now: Instant) -> f32 {
        let passed = now.saturating_duration_since(self.start);
        if passed >= self.span {
            return 1.;
        }
        passed.as_secs_f32() / self.span.as_secs_f32()
    }

    pub fn linear(&self, now: Instant) -> f32 {
        self.from + (self.to - self.from) * self.progress(now)
    }

    fn state(&self, now: Instant) -> (f32, f32) {
        let part = self.progress(now);
        if part >= 1. {
            return (self.to, 0.);
        }
        let Curve::Damped(pace) = self.curve else {
            let at = self.from + (self.to - self.from) * (1. - (1. - part).powi(3));
            return (at, 0.);
        };
        if part <= 0. {
            return (self.from, pace);
        }
        let span = self.span.as_secs_f32();
        let haste = Self::HASTE;
        let far = self.from - self.to;
        let push = pace * span + haste * far;
        let (left, fade) = (far + push * part, (-haste * part).exp());
        let last = (far + push) * (-haste).exp();
        let pace = fade * (push - haste * left) - 3. * last * part * part;
        (self.to + left * fade - last * part.powi(3), pace / span)
    }

    pub fn go(&mut self, to: f32, span: Duration, now: Instant) {
        if self.to == to {
            return;
        }
        let (from, pace) = self.state(now);
        *self = Self {
            curve: Curve::Damped(pace),
            ..Self::coast(from, to, span, now)
        };
    }

    pub fn reveal(&mut self, shown: bool, span: Duration, now: Instant, prepare: bool) -> bool {
        if prepare && shown && self.to == 0. && !self.moving(now) && enabled() {
            return true;
        }
        self.go(f32::from(shown), span, now);
        false
    }

    pub fn coast_to(&mut self, to: f32, span: Duration, now: Instant) {
        if self.end() != to {
            *self = Self::coast(self.at(now), to, span, now);
        }
    }

    pub fn wait(&mut self, time: Duration) {
        self.start += time;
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
        now.saturating_duration_since(self.start) < self.span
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
        let mut slide = Slide::rest(false);
        assert!(!slide.moving(start));
        slide.show(true, span, at(0));
        slide.show(true, span, at(50));
        let half = slide.at(at(100));
        assert!(half > 0.8 && half < 1.);
        slide.show(false, span, at(100));
        assert!((slide.at(at(100)) - half).abs() < 1e-6);
        assert!(slide.at(at(150)) < half);
        assert!(slide.moving(at(299)));
        assert!(!slide.moving(at(300)));
        assert_eq!(slide.at(at(300)), 0.);
        assert!(!slide.visible(at(300)));
        slide.show(true, Duration::ZERO, at(400));
        assert_eq!(slide.at(at(400)), 1.);
    }

    #[test]
    fn a_glide_turns_round_with_its_speed_and_lands() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut glide = Glide::rest(0.);
        let span = Duration::from_millis(480);
        glide.go(100., span, at(0));
        assert!((glide.at(at(120)) - 47.5).abs() < 0.5);
        let (place, pace) = glide.state(at(120));
        glide.go(0., span, at(120));
        let (same, still) = glide.state(at(120));
        assert!((same - place).abs() < 1e-3 && (still - pace).abs() < 1.);
        assert!(glide.at(at(130)) > place && glide.at(at(400)) < 10.);
        assert!(glide.moving(at(599)) && !glide.moving(at(601)));
        assert_eq!((glide.at(at(601)), glide.end()), (0., 0.));
    }

    #[test]
    fn a_glide_takes_in_new_goals_without_a_jolt_or_going_too_far() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut glide = Glide::rest(0.);
        let (mut last, mut fastest) = (0., 0_f32);
        for ms in 0..500 {
            if ms < 200 && ms % 40 == 0 {
                let (place, pace) = glide.state(at(ms));
                glide.go(glide.end() + 1., NOTCH, at(ms));
                let (still, same) = glide.state(at(ms));
                assert!((still - place).abs() < 1e-5 && (same - pace).abs() < 1e-3);
            }
            let here = glide.at(at(ms + 1));
            assert!(here >= last && here <= glide.end());
            fastest = fastest.max(here - last);
            last = here;
        }
        assert_eq!(last, 5.);
        assert!(!glide.moving(at(500)));
        assert!(fastest < 0.04, "{fastest}");
        glide.go(6., NOTCH, at(600));
        assert!(glide.at(at(700)) > 5.95);
    }
}
