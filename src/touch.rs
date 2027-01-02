mod load;
mod place;
mod record;
mod report;
mod story;
mod table;

use futures::channel::mpsc;
use gemma::{
    profiler::Owner,
    touch::{self, Did, What},
};
use gpui::{App, PlatformInput, Window, frame_observer::Phase};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    collections::VecDeque,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};
use story::{Happening, Kind, Slow, Story};

const BRIEF: Duration = Duration::from_millis(5);
const SOON: Duration = Duration::from_millis(50);
const LOOK: Duration = Duration::from_millis(100);
const KEPT: usize = 61;
const EVERY: Duration = Duration::from_secs(1);
const BEFORE: usize = 12;

pub use record::{Scene, clear, size};
pub use report::command;

pub struct Limits {
    pub hand: f64,
    pub picture: f64,
    pub opening: f64,
    pub gap: f64,
    pub tick: f64,
    pub stuck: f64,
    pub silent: f64,
    pub code: f64,
    pub project: f64,
    pub step: f64,
    pub first: f64,
}

pub static LIMITS: LazyLock<Limits> = LazyLock::new(|| {
    let more = std::env::var("GEMMA_LIMITS_TIMES").ok();
    let more = more.and_then(|text| text.parse().ok()).unwrap_or(1.);
    Limits {
        hand: 50. * more,
        picture: 100. * more,
        opening: 100. * more,
        gap: 50. * more,
        tick: 100. * more,
        stuck: 100. * more,
        silent: 2000. * more,
        code: 2000. * more,
        project: 3000. * more,
        step: 15000. * more,
        first: 1500. * more,
    }
});

impl Limits {
    fn passed(&self, happening: &Happening) -> bool {
        let slow = happening.slow();
        if slow.kind == Kind::Start {
            let most = match happening {
                Happening::Stuck(slow) if slow.verb != HANGS => self.first,
                _ => self.project,
            };
            return slow.longest() > most;
        }
        match happening {
            Happening::Lost(_) => true,
            Happening::Touch(slow) => {
                let opens = matches!(&*slow.verb, UNDO | MENU | LIBRARY | GROUP);
                let hand = if opens { self.opening } else { self.hand };
                slow.hand.is_some_and(|ms| ms > hand)
                    || slow.picture.is_some_and(|ms| ms > self.picture)
            }
            Happening::Stuck(slow) => slow.longest() > self.stuck,
            Happening::Gap(slow) => slow.longest() > self.gap,
            Happening::Tick(slow) => slow.longest() > self.tick,
            Happening::Job(slow) => {
                slow.longest()
                    > match &*slow.verb {
                        PROJECT => self.project,
                        CODE => self.code,
                        _ => self.step,
                    }
            }
        }
    }
}

pub const UNDO: &str = "undid or redid";
pub const MENU: &str = "opened a menu";
pub const LIBRARY: &str = "opened the library";
pub const GROUP: &str = "opened or left a group";
pub const PROJECT: &str = "open a project";
pub const CODE: &str = "load the code again";
pub const HANGS: &str = "the engine did not answer";
pub const STEP: &str = "a step of an AI";

thread_local! {
    static LAST: Cell<u64> = const { Cell::new(0) };
    static ENDED: Cell<Option<Instant>> = const { Cell::new(None) };
    static INSIDE: Cell<bool> = const { Cell::new(false) };
    static HOVER: Cell<Option<Instant>> = const { Cell::new(None) };
    static GUEST: Cell<bool> = const { Cell::new(false) };
}

pub fn by_guest<T>(does: impl FnOnce() -> T) -> T {
    let was = GUEST.replace(true);
    let done = does();
    GUEST.set(was);
    done
}

pub fn guest() -> bool {
    GUEST.get()
}

fn gesture(event: &PlatformInput) -> Option<&'static str> {
    Some(match event {
        PlatformInput::MouseDown(_) => "press",
        PlatformInput::MouseUp(_) => "release",
        PlatformInput::MouseMove(event) if event.pressed_button.is_some() => "move",
        PlatformInput::Scroll(_) => "wheel",
        PlatformInput::KeyDown(_) => "key",
        PlatformInput::Pinch(_) => "pinch",
        _ => return None,
    })
}

fn heard(phase: Phase) {
    touch::beat(match phase {
        Phase::Input(event, age) => {
            let Some(gesture) = gesture(event) else {
                HOVER.set(Some(Instant::now()));
                return;
            };
            LAST.set(LAST.get() + 1);
            INSIDE.set(true);
            What::Hand {
                touch: LAST.get(),
                gesture,
                age,
                guest: GUEST.get(),
            }
        }
        Phase::Handled(dirty) => {
            if let Some(began) = HOVER.take() {
                if began.elapsed() < BRIEF {
                    return;
                }
                let hover = What::Hand {
                    touch: 0,
                    gesture: "hover",
                    age: Duration::ZERO,
                    guest: false,
                };
                touch::beat_at(began, hover);
            } else {
                INSIDE.set(false);
                ENDED.set(Some(Instant::now()));
            }
            What::Handled(dirty)
        }
        Phase::Drawing => What::Drawing,
        Phase::Built(moving) => What::Built(moving),
        Phase::Presenting => What::Presenting,
        Phase::Presented(frame, waits) => What::Presented(frame, waits),
        Phase::Shown(frame, at) => What::Lit(frame, at),
        Phase::Unchanged => What::Unchanged,
        Phase::Failed => What::Failed,
    });
}

pub fn does(verb: &'static str, node: &str, part: &str) {
    if touch::on() {
        touch::beat(What::Does(Did::new(verb, node, part)));
    }
}

pub fn begin(job: &'static str) {
    touch::beat(What::Begin(job));
}

pub fn finish(job: &'static str) {
    touch::beat(What::Finish(job));
}

pub fn forget(job: &'static str) {
    touch::beat(What::Forget(job));
}

pub struct During(&'static str);

impl Drop for During {
    fn drop(&mut self) {
        finish(self.0);
    }
}

pub fn during(job: &'static str) -> During {
    begin(job);
    During(job)
}

pub fn queued(owner: Owner, did: impl FnOnce() -> Did) -> u64 {
    let recent = || ENDED.get().is_some_and(|at| at.elapsed() < SOON);
    if !touch::is_front(owner) || !INSIDE.get() && !recent() {
        return 0;
    }
    let touch = LAST.get();
    touch::beat(What::Queued(touch, did()));
    touch
}

pub struct Reply(());

impl Drop for Reply {
    fn drop(&mut self) {
        touch::beat(What::Done);
    }
}

pub fn reply(name: &'static str) -> Reply {
    touch::beat(What::Reply(name));
    Reply(())
}

pub fn front(owner: Owner) {
    touch::front(owner);
    crate::profile::focus(owner);
}

pub enum Ask {
    Alive(Instant),
    Scene(bool, std::sync::mpsc::Sender<Scene>),
}

pub fn watch(window: &mut Window, cx: &mut App) -> mpsc::UnboundedReceiver<Ask> {
    let (asks, asked) = mpsc::unbounded();
    let listens = thread::Builder::new()
        .name("gemma-touch".into())
        .spawn(move || listen(&asks));
    if listens.is_ok() {
        gpui::frame_observer::observe(window.window_handle().window_id().as_u64(), heard);
    }
    sees(window.is_visible());
    window
        .observe_window_visibility(|now, _, _| sees(now.is_visible()))
        .detach();
    cx.on_app_quit(|_| async { record::end() }).detach();
    asked
}

fn sees(yes: bool) {
    touch::beat(What::Seen(yes));
}

pub fn alive(asked: Instant, dirty: bool) {
    touch::beat(What::Alive(asked, dirty));
}

fn listen(asks: &mpsc::UnboundedSender<Ask>) {
    let Some(beats) = touch::Listener::start() else {
        return;
    };
    let mut story = Story::default();
    let mut load = load::Load::begin();
    let mut before = VecDeque::new();
    let mut place = place::Place::default();
    let mut measured = Instant::now();
    let recorder = record::Recorder::start(asks.clone());
    loop {
        let mut quiet = true;
        if place.slept() {
            story.wake(Instant::now());
        }
        while let Some(beat) = beats.next() {
            quiet &= matches!(beat.what, What::Alive(..));
            story.hear(beat);
        }
        let (now, lost) = (Instant::now(), beats.lost());
        recorder.miss(lost.min(1));
        story.pass(now, lost);
        for happening in &story.happened {
            let slow = happening.slow();
            if LIMITS.passed(happening) && crate::settings::record_slowdowns() {
                if load.last.is_null() {
                    load.measure();
                }
                recorder.write(slow.clone(), load.last.clone(), &before);
            }
            record::recall(&mut before, slow);
        }
        before.truncate(BEFORE);
        let mut kept = SECONDS.lock().unwrap_or_else(|e| e.into_inner());
        for happening in story.happened.drain(..) {
            keep(&mut kept, happening);
        }
        WAITS.store(story.waits(), Relaxed);
        drop(kept);
        if quiet && story.rests() {
            beats.rest();
            place = place::Place::default();
            story.see(Instant::now(), 1, place.lit());
            load = load::Load::begin();
            measured = Instant::now();
        } else {
            if measured.elapsed() > EVERY {
                measured = Instant::now();
                load.measure();
                story.see(Instant::now(), 1, place.lit());
                recorder.look();
            }
            let _ = asks.unbounded_send(Ask::Alive(Instant::now()));
            thread::sleep(LOOK);
        }
    }
}

struct Second {
    at: Instant,
    hand: Vec<(Instant, f32)>,
    picture: Vec<(Instant, f32)>,
    whole: Vec<(Instant, f32)>,
    slowest: Option<Slow>,
    stuck: Vec<f32>,
    gaps: Vec<f32>,
    ticks: Vec<f32>,
    lost: usize,
}

static SECONDS: Mutex<VecDeque<Second>> = Mutex::new(VecDeque::new());
static WAITS: AtomicUsize = AtomicUsize::new(0);

fn keep(kept: &mut VecDeque<Second>, happening: Happening) {
    let at = happening.slow().at;
    if kept
        .back()
        .is_none_or(|last| at.saturating_duration_since(last.at) >= Duration::from_secs(1))
    {
        if kept.len() == KEPT {
            kept.pop_front();
        }
        kept.push_back(Second {
            at,
            hand: vec![],
            picture: vec![],
            whole: vec![],
            slowest: None,
            stuck: vec![],
            gaps: vec![],
            ticks: vec![],
            lost: 0,
        });
    }
    let second = kept.back_mut().unwrap();
    match happening {
        Happening::Touch(slow) => {
            if slow.finished {
                let own = |ms| (slow.start, ms as f32);
                second.hand.extend(slow.hand.map(own));
                second.picture.extend(slow.picture.map(own));
                second.whole.push(own(slow.longest()));
            }
            let longest = second.slowest.as_ref().map_or(0., Slow::longest);
            if slow.longest() > longest {
                second.slowest = Some(slow);
            }
        }
        Happening::Stuck(slow) => second.stuck.push(slow.longest() as f32),
        Happening::Gap(slow) => second.gaps.push(slow.longest() as f32),
        Happening::Tick(slow) => second.ticks.push(slow.longest() as f32),
        Happening::Lost(_) => second.lost += 1,
        Happening::Job(_) => {}
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Spread {
    pub count: usize,
    pub middle_ms: f64,
    pub p95_ms: f64,
    pub longest_ms: f64,
}

impl Spread {
    fn of(times: impl Iterator<Item = f32>) -> Option<Self> {
        let mut times: Vec<_> = times.collect();
        times.sort_by(f32::total_cmp);
        let at = |share: f64| {
            let rank = (times.len() as f64 * share).ceil() as usize;
            f64::from(times[rank.saturating_sub(1)])
        };
        (!times.is_empty()).then(|| Self {
            count: times.len(),
            middle_ms: at(0.5),
            p95_ms: at(0.95),
            longest_ms: at(1.),
        })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Numbers {
    pub hand: Option<Spread>,
    pub picture: Option<Spread>,
    pub worst: Option<Slow>,
    pub stuck: Option<Spread>,
    pub gaps: Option<Spread>,
    pub late_ticks: Option<Spread>,
    pub lost: usize,
}

pub fn numbers(since: Instant) -> Numbers {
    thread::sleep(LOOK);
    let kept = SECONDS.lock().unwrap_or_else(|e| e.into_inner());
    let seconds = || kept.iter().filter(|second| second.at >= since);
    let spread = |part: fn(&Second) -> &Vec<f32>| Spread::of(seconds().flat_map(part).copied());
    let touches = |part: fn(&Second) -> &Vec<(Instant, f32)>| {
        Spread::of(seconds().flat_map(part).map(|(_, ms)| *ms))
    };
    let worst = seconds().filter_map(|second| second.slowest.as_ref());
    Numbers {
        hand: touches(|second| &second.hand),
        picture: touches(|second| &second.picture),
        worst: worst
            .max_by(|a, b| a.longest().total_cmp(&b.longest()))
            .cloned(),
        stuck: spread(|second| &second.stuck),
        gaps: spread(|second| &second.gaps),
        late_ticks: spread(|second| &second.ticks),
        lost: seconds().map(|second| second.lost).sum(),
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Times {
    pub hand: Vec<f32>,
    pub touches: Vec<[f32; 2]>,
    pub picture: Vec<f32>,
    pub stuck: Vec<f32>,
    pub gaps: Vec<f32>,
    pub worst: Option<Slow>,
    pub waits: usize,
    pub lost: usize,
}

pub fn times(since: Instant) -> Times {
    thread::sleep(LOOK);
    let kept = SECONDS.lock().unwrap_or_else(|e| e.into_inner());
    let seconds = || kept.iter().filter(|second| second.at >= since);
    let all = |part: fn(&Second) -> &Vec<f32>| seconds().flat_map(part).copied().collect();
    let touches = |part: fn(&Second) -> &Vec<(Instant, f32)>| {
        let own = kept.iter().flat_map(part);
        own.filter(|(start, _)| *start >= since).copied()
    };
    let whole = |(start, ms): (Instant, f32)| {
        let start = (start - since).as_secs_f32() * 1000.;
        [start, start + ms]
    };
    let worst = kept.iter().filter_map(|second| second.slowest.as_ref());
    let worst = worst.filter(|slow| slow.start >= since);
    Times {
        hand: touches(|second| &second.hand).map(|own| own.1).collect(),
        touches: touches(|second| &second.whole).map(whole).collect(),
        picture: touches(|second| &second.picture).map(|own| own.1).collect(),
        stuck: all(|second| &second.stuck),
        gaps: all(|second| &second.gaps),
        worst: worst
            .max_by(|a, b| a.longest().total_cmp(&b.longest()))
            .cloned(),
        waits: WAITS.load(Relaxed),
        lost: seconds().map(|second| second.lost).sum(),
    }
}
