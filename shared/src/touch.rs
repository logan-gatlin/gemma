use crate::profiler::Owner;
use arrayvec::ArrayString;
use concurrent_queue::ConcurrentQueue;
use std::{
    cell::Cell,
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed, Ordering::SeqCst},
    },
    thread::{self, Thread},
    time::{Duration, Instant},
};

pub type Name = ArrayString<32>;

pub fn name(text: &str) -> Name {
    let mut name = Name::new();
    for letter in text.chars() {
        if name.try_push(letter).is_err() {
            break;
        }
    }
    name
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Did {
    pub verb: &'static str,
    pub node: Name,
    pub part: Name,
}

impl Did {
    pub fn new(verb: &'static str, node: &str, part: &str) -> Self {
        Self {
            verb,
            node: name(node),
            part: name(part),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    Hand {
        touch: u64,
        gesture: &'static str,
        age: Duration,
        guest: bool,
    },
    Handled(bool),
    Does(Did),
    Reply(&'static str),
    Done,
    Drawing,
    Built(bool),
    Presenting,
    Presented(u64, bool),
    Lit(u64, Instant),
    Unchanged,
    Failed,
    Alive(Instant, bool),
    Queued(u64, Did),
    Sent(u64, &'static str),
    Shown {
        touch: u64,
        own: bool,
        whole: bool,
    },
    Taken(u64, &'static str),
    Handed(u64),
    Painting(u64),
    Answered(u64),
    Idle,
    Ask(&'static str),
    Rested(Duration),
    Ran {
        stage: &'static str,
        node: Name,
        time: Duration,
    },
    Told,
    Tick(Duration),
    Holds(&'static str, Name),
    Seen(bool),
    Front,
    Begin(&'static str),
    Finish(&'static str),
    Forget(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub at: Instant,
    pub what: What,
}

const ROOM: usize = 1 << 14;

static ON: AtomicBool = AtomicBool::new(false);
static RESTS: AtomicBool = AtomicBool::new(false);
static LOST: AtomicU64 = AtomicU64::new(0);
static FRONT: AtomicU64 = AtomicU64::new(0);
static ROUNDS: AtomicU64 = AtomicU64::new(0);
static LISTENER: OnceLock<Thread> = OnceLock::new();
static BEATS: LazyLock<ConcurrentQueue<Beat>> = LazyLock::new(|| ConcurrentQueue::bounded(ROOM));

thread_local! {
    static ROUND: Cell<u64> = const { Cell::new(0) };
}

pub fn on() -> bool {
    ON.load(Relaxed)
}

pub fn beat(what: What) {
    if on() {
        beat_at(Instant::now(), what);
    }
}

pub fn beat_at(at: Instant, what: What) {
    if !on() {
        return;
    }
    if BEATS.push(Beat { at, what }).is_err() {
        LOST.fetch_add(1, Relaxed);
    }
    if RESTS.load(SeqCst)
        && RESTS.swap(false, SeqCst)
        && let Some(listener) = LISTENER.get()
    {
        listener.unpark();
    }
}

pub fn front(owner: Owner) {
    if FRONT.load(Relaxed) != owner.number() {
        beat(What::Front);
        FRONT.store(owner.number(), Relaxed);
    }
}

pub fn is_front(owner: Owner) -> bool {
    on() && FRONT.load(Relaxed) == owner.number()
}

pub fn beat_of(owner: Owner, what: What) {
    if is_front(owner) {
        beat_at(Instant::now(), what);
    }
}

pub fn send_round(owner: Owner, what: &'static str) -> u64 {
    if !is_front(owner) {
        return 0;
    }
    let round = ROUNDS.fetch_add(1, Relaxed) + 1;
    beat(What::Sent(round, what));
    round
}

pub fn take_round(round: u64, what: &'static str) {
    ROUND.set(round);
    if round > 0 {
        beat(What::Taken(round, what));
    }
}

pub fn round() -> u64 {
    ROUND.get()
}

pub fn leave_round(handed: bool) {
    let round = ROUND.take();
    if round > 0 {
        beat(if handed {
            What::Handed(round)
        } else {
            What::Answered(round)
        });
    }
}

pub fn paint<T>(round: u64, work: impl FnOnce() -> T) -> T {
    if round > 0 {
        beat(What::Painting(round));
    }
    let done = work();
    if round > 0 {
        beat(What::Answered(round));
    }
    done
}

#[derive(serde::Deserialize)]
struct Told(f64, Vec<(String, String, f64)>);

pub fn told(line: &[u8]) {
    let Ok(Told(rested, nodes)) = serde_json::from_slice(line) else {
        return;
    };
    let time = |ms: f64| Duration::from_secs_f64(ms.clamp(0., 1e9) / 1000.);
    for (stage, node, ms) in nodes {
        let stage = if stage == "display" { "card" } else { "node" };
        beat(What::Ran {
            stage,
            node: name(&node),
            time: time(ms),
        });
    }
    if rested > 0. {
        beat(What::Rested(time(rested)));
    }
}

pub struct Asking(());

impl Drop for Asking {
    fn drop(&mut self) {
        beat(What::Told);
    }
}

pub fn ask(owner: Owner, request: &[u8]) -> Option<Asking> {
    is_front(owner).then(|| {
        let word = request.get(2..).unwrap_or_default();
        let word = word.split(|b| *b == b'"').next().unwrap_or_default();
        beat(What::Ask(asked(word)));
        Asking(())
    })
}

fn asked(word: &[u8]) -> &'static str {
    match word {
        b"advance" | b"play" => "engine: tick",
        b"snapshot" | b"landed" | b"preview" => "engine: cards",
        b"run" => "engine: new graph",
        b"touch" | b"uiAction" => "engine: control",
        b"init" => "engine: start",
        b"register" | b"compile" | b"reloadImports" | b"installUi" => "engine: load code",
        b"windows" => "engine: windows",
        b"picture" | b"photo" | b"pose" => "engine: picture",
        b"save" | b"saved" => "engine: save",
        b"aim" => "engine: aim",
        b"execute" => "engine: node",
        b"ports" | b"facePorts" | b"portCap" | b"traceValues" => "engine: ports",
        b"faults" | b"inspect" | b"memories" => "engine: inspect",
        _ => "engine: other",
    }
}

pub struct Listener(());

impl Listener {
    pub fn start() -> Option<Self> {
        LISTENER.set(thread::current()).ok()?;
        LazyLock::force(&BEATS);
        ON.store(true, SeqCst);
        Some(Self(()))
    }

    pub fn next(&self) -> Option<Beat> {
        BEATS.pop().ok()
    }

    pub fn lost(&self) -> u64 {
        LOST.swap(0, Relaxed)
    }

    pub fn rest(&self) {
        RESTS.store(true, SeqCst);
        while BEATS.is_empty() && RESTS.load(SeqCst) {
            thread::park();
        }
        RESTS.store(false, SeqCst);
    }
}
