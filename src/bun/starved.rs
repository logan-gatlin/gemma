use std::{
    collections::HashMap,
    fs, process,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Starved {
    threads: HashMap<String, Times>,
    stalled: Duration,
    looked: Option<Instant>,
}

struct Times {
    ran: u64,
    late: u64,
    turns: u64,
    ready: bool,
    faults: u64,
    fetching: bool,
}

thread_local! {
    static THREAD: u32 = thread().unwrap_or_default();
}

fn thread() -> Option<u32> {
    let path = fs::read_link("/proc/thread-self").ok()?;
    path.file_name()?.to_str()?.parse().ok()
}

pub fn this_thread() -> u32 {
    THREAD.with(|thread| *thread)
}

fn times(thread: &fs::DirEntry) -> Option<(String, Times)> {
    let read = |name| fs::read_to_string(thread.path().join(name)).ok();
    let (times, stat) = (read("schedstat")?, read("stat")?);
    let mut times = times.split_whitespace().map_while(|time| time.parse().ok());
    let mut stat = stat.rsplit_once(") ")?.1.split(' ');
    let state = stat.next()?;
    let times = Times {
        ran: times.next()?,
        late: times.next()?,
        turns: times.next()?,
        ready: state == "R",
        faults: stat.nth(8)?.parse().ok()?,
        fetching: state == "D",
    };
    Some((thread.file_name().into_string().ok()?, times))
}

fn stalled() -> Duration {
    let text = fs::read_to_string("/proc/pressure/memory").unwrap_or_default();
    let total = text.lines().next().and_then(|some| some.rsplit_once('='));
    Duration::from_micros(total.map_or(0, |(_, total)| total.parse().unwrap_or(0)))
}

fn threads(process: u32) -> impl Iterator<Item = fs::DirEntry> {
    let threads = fs::read_dir(format!("/proc/{process}/task"));
    threads.into_iter().flatten().flatten()
}

fn family(process: u32) -> Vec<u32> {
    let mut family = vec![process];
    let mut next = 0;
    while let Some(process) = family.get(next) {
        let children = threads(*process).flat_map(|thread| {
            let ids = fs::read_to_string(thread.path().join("children")).unwrap_or_default();
            let ids = ids.split_whitespace().filter_map(|id| id.parse().ok());
            ids.collect::<Vec<u32>>()
        });
        let children: Vec<_> = children.collect();
        family.extend(children);
        next += 1;
    }
    family
}

impl Starved {
    pub fn since(&mut self, process: u32) -> Duration {
        self.look([process], None)
    }

    pub fn family_since(&mut self, process: u32) -> Duration {
        self.look(family(process), None)
    }

    pub fn turns_since(&mut self, process: u32, asking: u32) -> Duration {
        self.look([process], Some(asking.to_string()))
    }

    fn look(
        &mut self,
        processes: impl IntoIterator<Item = u32>,
        asking: Option<String>,
    ) -> Duration {
        let own = threads(process::id())
            .filter(|thread| asking.as_deref().is_some_and(|id| thread.file_name() == id));
        let threads = processes.into_iter().flat_map(threads).chain(own);
        let threads: HashMap<_, _> = threads.filter_map(|thread| times(&thread)).collect();
        let now = Instant::now();
        let passed = self
            .looked
            .replace(now)
            .map_or(0, |then| (now - then).as_nanos() as u64);
        let (mut most, mut asked, mut fetched) = (0, 0, false);
        for (id, times) in &threads {
            let Some(old) = self.threads.get(id) else {
                continue;
            };
            let more = if times.ready && times.turns == old.turns {
                passed.saturating_sub(times.ran.saturating_sub(old.ran))
            } else {
                times.late.saturating_sub(old.late)
            };
            if asking.as_ref() == Some(id) {
                asked = more;
            } else {
                most = most.max(more);
            }
            fetched |= times.fetching || times.faults > old.faults;
        }
        self.threads = threads;
        let stalled = stalled();
        let paged = stalled.saturating_sub(std::mem::replace(&mut self.stalled, stalled));
        let paged = if fetched { paged } else { Duration::ZERO };
        (Duration::from_nanos(most + asked) + paged).min(Duration::from_nanos(passed))
    }
}
