use std::{
    collections::HashMap,
    fs,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Starved {
    threads: HashMap<String, Times>,
    looked: Option<Instant>,
}

struct Times {
    ran: u64,
    late: u64,
    turns: u64,
    ready: bool,
}

fn times(thread: &fs::DirEntry) -> Option<(String, Times)> {
    let read = |name| fs::read_to_string(thread.path().join(name)).ok();
    let (times, stat) = (read("schedstat")?, read("stat")?);
    let mut times = times.split_whitespace().map_while(|time| time.parse().ok());
    let times = Times {
        ran: times.next()?,
        late: times.next()?,
        turns: times.next()?,
        ready: stat.rsplit_once(") ")?.1.starts_with('R'),
    };
    Some((thread.file_name().into_string().ok()?, times))
}

impl Starved {
    pub fn since(&mut self, process: u32) -> Duration {
        let threads = fs::read_dir(format!("/proc/{process}/task"));
        let threads = threads.into_iter().flatten().flatten();
        let threads: HashMap<_, _> = threads.filter_map(|thread| times(&thread)).collect();
        let now = Instant::now();
        let passed = self
            .looked
            .replace(now)
            .map_or(0, |then| (now - then).as_nanos() as u64);
        let more = threads.iter().filter_map(|(id, times)| {
            let old = self.threads.get(id)?;
            Some(if times.ready && times.turns == old.turns {
                passed.saturating_sub(times.ran.saturating_sub(old.ran))
            } else {
                times.late.saturating_sub(old.late)
            })
        });
        let most = more.max().unwrap_or_default();
        self.threads = threads;
        Duration::from_nanos(most)
    }
}
