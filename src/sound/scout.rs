use super::clip::{Recording, Survey};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant, SystemTime},
};

const CHECK: Duration = Duration::from_secs(1);
const SLICE: Duration = Duration::from_millis(60);

type Stamp = Option<(SystemTime, u64)>;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fact {
    pub file: PathBuf,
    pub turn: u32,
    pub seconds: Option<f64>,
    pub error: Option<String>,
    pub shape: Vec<f32>,
    pub whole: bool,
}

impl Fact {
    pub fn new(file: &Path) -> Self {
        let opened = Recording::open(file);
        Self {
            file: file.to_owned(),
            turn: 0,
            seconds: opened.as_ref().ok().map(|recording| recording.seconds()),
            error: opened.err(),
            shape: vec![],
            whole: true,
        }
    }
}

struct Seen {
    stamp: Stamp,
    newest: Stamp,
    fact: Fact,
    survey: Option<Survey>,
}

fn stamp(file: &Path) -> Stamp {
    let about = file.metadata().ok()?;
    Some((about.modified().ok()?, about.len()))
}

impl Seen {
    fn new(file: &Path, turn: u32) -> Self {
        let stamp = stamp(file);
        let fact = Fact::new(file);
        let survey = Recording::open(file)
            .ok()
            .and_then(|recording| Survey::new(file, recording.frames).ok());
        Self {
            stamp,
            newest: stamp,
            fact: Fact {
                turn,
                whole: survey.is_none(),
                ..fact
            },
            survey,
        }
    }

    fn work(&mut self) {
        let start = Instant::now();
        while let Some(survey) = &mut self.survey
            && start.elapsed() < SLICE
        {
            self.fact.whole = survey.step();
            if self.fact.whole || start.elapsed() >= SLICE {
                self.fact.shape = survey.shape();
            }
            if self.fact.whole {
                self.survey = None;
            }
        }
    }

    fn is_new(&mut self) -> bool {
        let now = stamp(&self.fact.file);
        now == std::mem::replace(&mut self.newest, now) && now != self.stamp
    }
}

pub struct Scout {
    wants: Sender<Vec<PathBuf>>,
    news: Receiver<Fact>,
    unknown: BTreeSet<PathBuf>,
    early: Vec<Fact>,
}

impl Default for Scout {
    fn default() -> Self {
        let (wants, wanted) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("gemma-scout".into())
            .spawn(move || watch(&wanted, &tell));
        Self {
            wants,
            news,
            unknown: BTreeSet::new(),
            early: vec![],
        }
    }
}

impl Scout {
    pub fn look(&mut self, files: Vec<PathBuf>) {
        self.unknown.extend(files.iter().cloned());
        let _ = self.wants.send(files);
    }

    pub fn news(&mut self) -> Vec<Fact> {
        let mut news = BTreeMap::new();
        for fact in self.early.drain(..).chain(self.news.try_iter()) {
            self.unknown.remove(&fact.file);
            news.insert(fact.file.clone(), fact);
        }
        news.into_values().collect()
    }

    pub fn wait(&mut self, timeout: Duration) -> bool {
        let start = Instant::now();
        let mut missing = self.unknown.clone();
        if missing.is_empty() {
            return false;
        }
        while !missing.is_empty() {
            let left = timeout.saturating_sub(start.elapsed());
            let Ok(fact) = self.news.recv_timeout(left) else {
                return false;
            };
            missing.remove(&fact.file);
            self.early.push(fact);
        }
        true
    }
}

fn watch(wanted: &Receiver<Vec<PathBuf>>, news: &Sender<Fact>) {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
    let mut files = BTreeMap::<PathBuf, Seen>::new();
    let mut checked = Instant::now();
    loop {
        let busy = files.values().any(|seen| seen.survey.is_some());
        let wait = if busy { Duration::ZERO } else { CHECK };
        match wanted.recv_timeout(wait) {
            Ok(paths) => {
                for path in paths {
                    let seen = files
                        .entry(path)
                        .or_insert_with_key(|path| Seen::new(path, 0));
                    let _ = news.send(seen.fact.clone());
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if checked.elapsed() >= CHECK {
            checked = Instant::now();
            for (path, seen) in &mut files {
                if seen.is_new() {
                    *seen = Seen::new(path, seen.fact.turn + 1);
                    let _ = news.send(seen.fact.clone());
                }
            }
        }
        if let Some(seen) = files.values_mut().find(|seen| seen.survey.is_some()) {
            seen.work();
            let _ = news.send(seen.fact.clone());
        }
    }
}
