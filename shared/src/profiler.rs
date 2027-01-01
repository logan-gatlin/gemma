use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    sync::{
        LazyLock, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

static EPOCH: AtomicU64 = AtomicU64::new(0);
static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);

type Stage = Cow<'static, str>;
type Key = (Stage, String);

#[derive(Default)]
struct State {
    project: Option<(Owner, Instant)>,
    rows: HashMap<Key, Stats>,
    counters: BTreeMap<String, u64>,
    open: HashMap<u64, (Key, Instant)>,
    serial: u64,
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

const PER_OCTAVE: f64 = 8.;

#[derive(Default)]
struct Stats {
    count: u64,
    total: f64,
    max: f64,
    buckets: BTreeMap<u32, u64>,
    running: bool,
}

impl Stats {
    fn record(&mut self, ms: f64) {
        self.merge(1, ms, ms);
        let bucket = ((ms * 1000.).max(1.).log2() * PER_OCTAVE).round() as u32;
        *self.buckets.entry(bucket).or_default() += 1;
    }

    fn merge(&mut self, count: u64, total: f64, max: f64) {
        self.count += count;
        self.total += total;
        self.max = self.max.max(max);
    }

    fn percentile(&self, share: f64) -> Option<f64> {
        let rank = (self.buckets.values().sum::<u64>() as f64 * share).ceil() as u64;
        let mut seen = 0;
        self.buckets.iter().find_map(|(bucket, count)| {
            seen += count;
            let ms = (f64::from(*bucket) / PER_OCTAVE).exp2() / 1000.;
            (seen >= rank).then(|| ms.min(self.max))
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub stage: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    pub count: u64,
    pub total_ms: f64,
    pub avg_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p95_ms: Option<f64>,
    pub max_ms: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub running: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recording {
    pub seconds: f64,
    pub rows: Vec<Row>,
    pub counters: BTreeMap<String, u64>,
}

pub fn recording() -> Option<u64> {
    let epoch = EPOCH.load(Ordering::Relaxed);
    (epoch % 2 == 1).then_some(epoch)
}

#[must_use]
pub struct Span {
    epoch: u64,
    serial: u64,
}

impl Drop for Span {
    fn drop(&mut self) {
        let now = Instant::now();
        let mut state = state();
        if recording() == Some(self.epoch)
            && let Some((key, start)) = state.open.remove(&self.serial)
        {
            let ms = (now - start).as_secs_f64() * 1000.;
            state.rows.entry(key).or_default().record(ms);
        }
    }
}

pub fn span(stage: &'static str) -> Option<Span> {
    recording().and_then(|_| begin(stage.into(), String::new()))
}

pub fn node_span(stage: &'static str, node: &str) -> Option<Span> {
    recording().and_then(|_| begin(stage.into(), node.to_owned()))
}

pub fn named_span(stage: impl FnOnce() -> String) -> Option<Span> {
    recording().and_then(|_| begin(stage().into(), String::new()))
}

fn begin(stage: Stage, node: String) -> Option<Span> {
    open(&mut state(), stage, node)
}

fn open(state: &mut State, stage: Stage, node: String) -> Option<Span> {
    let epoch = recording()?;
    state.serial += 1;
    let serial = state.serial;
    state.open.insert(serial, ((stage, node), Instant::now()));
    Some(Span { epoch, serial })
}

pub fn record(stage: &'static str, time: Duration) {
    if recording().is_some() {
        let key = (stage.into(), String::new());
        let ms = time.as_secs_f64() * 1000.;
        state().rows.entry(key).or_default().record(ms);
    }
}

pub fn add(stage: &'static str, count: u64, total: Duration, max: Duration) {
    if count > 0 && recording().is_some() {
        let key = (stage.into(), String::new());
        let [total, max] = [total, max].map(|time| time.as_secs_f64() * 1000.);
        let mut state = state();
        state.rows.entry(key).or_default().merge(count, total, max);
    }
}

pub fn count(name: impl Into<String>, n: u64) {
    if recording().is_some() {
        *state().counters.entry(name.into()).or_default() += n;
    }
}

#[derive(Deserialize)]
pub struct Script(
    u64,
    Option<String>,
    f64,
    Vec<(String, String, u64, f64, f64)>,
);

pub fn merge(Script(epoch, operation, ms, nodes): Script) {
    let mut state = state();
    if recording() != Some(epoch) {
        return;
    }
    if let Some(operation) = operation {
        let key = (format!("javascript: {operation}").into(), String::new());
        state.rows.entry(key).or_default().record(ms);
    }
    for (stage, node, count, total, max) in nodes {
        let key = (stage.into(), node);
        state.rows.entry(key).or_default().merge(count, total, max);
    }
}

pub struct Session {
    start: Instant,
    epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner(u64);

impl Default for Owner {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl Owner {
    pub fn number(self) -> u64 {
        self.0
    }

    pub fn start(self) -> Option<Session> {
        let mut state = state();
        if recording().is_some() {
            return None;
        }
        let start = Instant::now();
        *state = State {
            project: Some((self, start)),
            ..State::default()
        };
        let epoch = EPOCH.fetch_add(1, Ordering::Relaxed) + 1;
        Some(Session { start, epoch })
    }

    pub fn active(self) -> Option<(u64, Instant)> {
        let epoch = recording()?;
        let state = state();
        let (owner, start) = state.project?;
        (self == owner && recording() == Some(epoch)).then_some((epoch, start))
    }

    pub fn card_span(self, stage: &'static str, node: &str) -> Option<Span> {
        recording()?;
        let mut state = state();
        if state.project?.0 != self {
            return None;
        }
        open(&mut state, stage.into(), node.to_owned())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if recording() == Some(self.epoch) {
            self.stop();
        }
    }
}

impl Session {
    fn stop(&self) -> State {
        let mut state = state();
        EPOCH.fetch_add(1, Ordering::Relaxed);
        std::mem::take(&mut state)
    }

    pub fn finish(self) -> Recording {
        let State {
            mut rows,
            counters,
            open,
            ..
        } = self.stop();
        let now = Instant::now();
        let elapsed = now - self.start;
        for (key, start) in open.into_values() {
            let row = rows.entry(key).or_default();
            row.record((now - start).as_secs_f64() * 1000.);
            row.running = true;
        }
        let mut rows: Vec<_> = rows
            .into_iter()
            .map(|((stage, node), stats)| Row {
                stage: stage.into_owned(),
                node: (!node.is_empty()).then_some(node),
                count: stats.count,
                total_ms: stats.total,
                avg_ms: stats.total / stats.count.max(1) as f64,
                p95_ms: stats.percentile(0.95),
                max_ms: stats.max,
                running: stats.running,
            })
            .collect();
        rows.sort_by(|a, b| {
            (b.total_ms.total_cmp(&a.total_ms))
                .then_with(|| (&a.stage, &a.node).cmp(&(&b.stage, &b.node)))
        });
        Recording {
            seconds: elapsed.as_secs_f64(),
            rows,
            counters,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_stay_close_and_never_pass_the_maximum() {
        let mut stats = Stats::default();
        for i in 1..=100 {
            stats.record(f64::from(i));
        }
        let p95 = stats.percentile(0.95).unwrap();
        assert!((p95 / 95. - 1.).abs() < 0.05, "{p95}");
        assert!(stats.percentile(1.).unwrap() <= 100.);
        let mut stats = Stats::default();
        stats.merge(10, 5., 2.);
        assert_eq!(stats.percentile(0.95), None);
    }
}
