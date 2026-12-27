use super::{Sample, mic::Subscription, output};
use gemma_shared::profiler;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

pub struct Block {
    pub device: String,
    pub group: String,
    pub start: Instant,
    pub end: Instant,
    pub period: Duration,
    pub speed: f64,
    pub samples: Vec<Sample>,
}

pub struct Capture {
    pub generation: u64,
    pub lost: u64,
    pub device: String,
    pub samples: Vec<Sample>,
}

#[derive(Default)]
struct Admissions {
    pace: Option<(f64, Duration)>,
    resumed: bool,
    starts: BTreeMap<String, Starts>,
    devices: BTreeMap<String, bool>,
    queued: BTreeMap<String, usize>,
    refused: BTreeSet<(String, String)>,
    changed: BTreeMap<(String, String), u64>,
}

enum Starts {
    Lost(BTreeSet<String>),
    Begun(BTreeSet<String>),
}

impl Admissions {
    fn starts(&mut self, device: &str) -> &mut Starts {
        self.starts.entry(device.to_owned()).or_insert_with(|| {
            if self.resumed {
                Starts::Begun(BTreeSet::new())
            } else {
                Starts::Lost(BTreeSet::new())
            }
        })
    }

    fn miss(&mut self, device: &str, group: &str) {
        match self.starts(device) {
            Starts::Lost(groups) => groups.insert(group.to_owned()),
            Starts::Begun(groups) => groups.remove(group),
        };
    }
}

#[derive(Default)]
pub(crate) struct Client {
    groups: Mutex<Admissions>,
    pub id: u64,
    pub stopped: Arc<AtomicBool>,
}

impl Client {
    pub fn new(id: u64, resumed: bool) -> Self {
        let client = Self {
            id,
            ..Self::default()
        };
        client.state().resumed = resumed;
        client
    }

    fn state(&self) -> MutexGuard<'_, Admissions> {
        self.groups.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn reset(&self, device: &str) {
        self.state()
            .starts
            .insert(device.to_owned(), Starts::Begun(BTreeSet::new()));
    }

    pub fn begin(&self, block: &Block) -> bool {
        let mut state = self.state();
        let pace = (block.speed, block.period);
        if state.pace.replace(pace).is_some_and(|old| old != pace) {
            state.resumed = true;
            state.starts.clear();
        }
        match state.starts(&block.device) {
            Starts::Begun(groups) => groups.insert(block.group.clone()),
            Starts::Lost(groups) => groups.remove(&block.group),
        }
    }

    pub fn tell(&self, device: &str, available: bool) {
        if !available {
            self.reset(device);
        }
        self.state().devices.insert(device.to_owned(), available);
    }

    pub fn admission(&self, block: &Block, accepted: bool) {
        let mut state = self.state();
        if accepted && state.refused.is_empty() {
            return;
        }
        let key = (block.device.clone(), block.group.clone());
        if accepted {
            if state.refused.remove(&key) {
                state.changed.entry(key).or_default();
            }
        } else {
            state.miss(&block.device, &block.group);
            state.refused.insert(key.clone());
            *state.changed.entry(key).or_default() += block.samples.len() as u64;
        }
    }

    pub fn lost(&self, device: &str, group: &str, frames: u64) {
        let mut state = self.state();
        state.miss(device, group);
        *state
            .changed
            .entry((device.to_owned(), group.to_owned()))
            .or_default() += frames;
    }

    pub fn changes(&self) -> Vec<(String, String, bool, u64)> {
        let mut state = self.state();
        std::mem::take(&mut state.changed)
            .into_iter()
            .map(|(key, lost)| {
                let ok = !state.refused.contains(&key);
                (key.0, key.1, ok, lost)
            })
            .collect()
    }

    pub fn reserve(&self, block: &Block) -> bool {
        let mut state = self.state();
        let n = state.queued.entry(block.device.clone()).or_default();
        let total = *n + block.samples.capacity() + 64;
        if total > 1 << 22 {
            return false;
        }
        *n = total;
        true
    }

    pub fn received(&self, block: &Block) {
        if let Some(n) = self.state().queued.get_mut(&block.device) {
            *n -= block.samples.capacity() + 64;
        }
    }
}

pub struct Audio {
    resumed: bool,
    output: Option<Arc<Client>>,
    speed: f64,
    inputs: BTreeMap<String, Subscription>,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            output: None,
            resumed: false,
            speed: 1.,
            inputs: BTreeMap::new(),
        }
    }
}

impl Audio {
    pub fn speed(&mut self, speed: f64) {
        if (0.25..=4.).contains(&speed) && self.speed != speed {
            self.speed = speed;
            for input in self.inputs.values_mut() {
                input.speed(speed);
            }
        }
    }

    pub fn send(&mut self, block: Block) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        if !(0.25..=4.).contains(&block.speed) || block.end < block.start {
            return;
        }
        let client = self
            .output
            .get_or_insert_with(|| Arc::new(Client::new(NEXT.fetch_add(1, Relaxed), self.resumed)));
        if !client.reserve(&block) {
            client.admission(&block, false);
            profiler::count("sound: overflow frames", block.samples.len() as u64);
            return;
        }
        output::send(client.clone(), block);
    }

    pub fn inputs(&mut self, names: Vec<String>) {
        self.inputs.retain(|name, _| names.contains(name));
        for name in names {
            self.inputs
                .entry(name)
                .or_insert_with_key(|device| Subscription::open(device, self.speed));
        }
    }

    pub fn drain(&mut self) -> Vec<Capture> {
        self.inputs
            .iter()
            .filter_map(|(name, input)| input.drain(name))
            .collect()
    }

    pub fn groups(&mut self) -> Vec<(String, String, bool, u64)> {
        let Some(client) = &self.output else {
            return vec![];
        };
        client.changes()
    }

    pub fn devices(&mut self) -> Vec<(String, bool, bool)> {
        let mut changes = vec![];
        if let Some(client) = &self.output {
            changes.extend(
                std::mem::take(&mut client.state().devices)
                    .into_iter()
                    .map(|(name, ok)| (name, false, ok)),
            );
        }
        for (name, input) in &mut self.inputs {
            if let Some(ok) = input.changed() {
                changes.push((name.clone(), true, ok));
            }
        }
        changes
    }

    pub fn pause(&mut self) {
        self.resumed = true;
        if let Some(client) = self.output.take() {
            client.stopped.store(true, Relaxed);
            output::stop(client.id);
        }
        self.inputs.clear();
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_group_fault_stays_until_its_own_next_admission() {
        let client = Client::default();
        let now = Instant::now();
        let mut block = Block {
            device: "room".into(),
            group: "a".into(),
            start: now,
            end: now,
            period: Duration::ZERO,
            speed: 1.,
            samples: vec![[0.; 2]; 400],
        };
        client.admission(&block, false);
        block.group = "b".into();
        client.admission(&block, true);
        assert_eq!(client.changes(), [("room".into(), "a".into(), false, 400)]);
        block.group = "a".into();
        client.admission(&block, false);
        client.admission(&block, false);
        client.admission(&block, true);
        assert_eq!(client.changes(), [("room".into(), "a".into(), true, 800)]);
    }
}
