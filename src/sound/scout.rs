use super::clip::{Opened, Recording, Survey};
use gemma_shared::Watched;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const CHECK: Duration = Duration::from_secs(1);
const SLICE: Duration = Duration::from_millis(60);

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
    pub fn new(file: &Path, turn: u32, opened: &Opened) -> Self {
        Self {
            file: file.to_owned(),
            turn,
            seconds: opened.as_ref().ok().map(|recording| recording.seconds),
            error: opened.as_ref().err().cloned(),
            shape: vec![],
            whole: true,
        }
    }
}

struct Seen {
    watched: Watched,
    fact: Fact,
    survey: Option<Survey>,
    #[expect(dead_code)]
    held: Option<Arc<Recording>>,
}

impl Seen {
    fn new(file: &Path, turn: u32) -> Self {
        let watched = Watched::new(file);
        let opened = Recording::open(file);
        let mut fact = Fact::new(file, turn, &opened);
        let held = opened.ok();
        let survey = held
            .as_ref()
            .and_then(|recording| Survey::new(file, recording.frames).ok());
        fact.whole = survey.is_none();
        Self {
            watched,
            fact,
            survey,
            held,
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
}

pub struct Scout {
    wants: Sender<Vec<(PathBuf, bool)>>,
    news: Receiver<Fact>,
}

impl Default for Scout {
    fn default() -> Self {
        let (wants, wanted) = mpsc::channel();
        let (tell, news) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("gemma-scout".into())
            .spawn(move || watch(&wanted, &tell));
        Self { wants, news }
    }
}

impl Scout {
    pub fn look(&self, files: Vec<(PathBuf, bool)>) {
        let _ = self.wants.send(files);
    }

    pub fn news(&self) -> Vec<Fact> {
        let news = self.news.try_iter();
        let news: BTreeMap<_, _> = news.map(|fact| (fact.file.clone(), fact)).collect();
        news.into_values().collect()
    }
}

fn watch(wanted: &Receiver<Vec<(PathBuf, bool)>>, news: &Sender<Fact>) {
    #[cfg(target_os = "linux")]
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
    }
    let mut files = BTreeMap::<PathBuf, Seen>::new();
    let mut checked = Instant::now();
    loop {
        let busy = files.values().any(|seen| seen.survey.is_some());
        let wait = match files.is_empty() {
            true => Duration::MAX,
            false if busy => Duration::ZERO,
            false => CHECK,
        };
        match wanted.recv_timeout(wait) {
            Ok(paths) => {
                for (path, wanted) in paths {
                    if !wanted {
                        files.remove(&path);
                        continue;
                    }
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
                if seen.watched.changed(path) {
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
