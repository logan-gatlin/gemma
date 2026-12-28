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

pub type DeviceChange = (String, bool, Result<u16, String>);

pub struct Block {
    pub pairs: u32,
    pub device: String,
    pub group: String,
    pub start: Instant,
    pub end: Instant,
    pub period: Duration,
    pub speed: f64,
    pub samples: Vec<Sample>,
}

impl Block {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.pairs.count_ones() as usize
    }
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
    devices: BTreeMap<String, Result<u16, String>>,
    queued: BTreeMap<String, usize>,
    lost: BTreeMap<(String, String), u64>,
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

    pub fn tell(&self, device: &str, available: Result<u16, String>) {
        if available.is_err() {
            self.reset(device);
        }
        self.state().devices.insert(device.to_owned(), available);
    }

    pub fn lost(&self, device: &str, group: &str, frames: u64) {
        let mut state = self.state();
        state.miss(device, group);
        *state
            .lost
            .entry((device.to_owned(), group.to_owned()))
            .or_default() += frames;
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

    fn client(&mut self) -> &Arc<Client> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        self.output
            .get_or_insert_with(|| Arc::new(Client::new(NEXT.fetch_add(1, Relaxed), self.resumed)))
    }

    pub fn retry(&mut self, device: String) {
        output::retry(self.client().clone(), device);
    }

    pub fn send(&mut self, block: Block) {
        if !(0.25..=4.).contains(&block.speed)
            || block.end < block.start
            || block.pairs == 0
            || !block
                .samples
                .len()
                .is_multiple_of(block.pairs.count_ones() as usize)
        {
            return;
        }
        let client = self.client();
        if !client.reserve(&block) {
            let frames = block.frames() as u64;
            client.lost(&block.device, &block.group, frames);
            profiler::count("sound: overflow frames", frames);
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

    pub fn lost(&mut self) -> Vec<(String, String, u64)> {
        let Some(client) = &self.output else {
            return vec![];
        };
        std::mem::take(&mut client.state().lost)
            .into_iter()
            .map(|((device, group), frames)| (device, group, frames))
            .collect()
    }

    pub fn devices(&mut self) -> Vec<DeviceChange> {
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
                changes.push((
                    name.clone(),
                    true,
                    if ok {
                        Ok(2)
                    } else {
                        Err("This sound input is unavailable".into())
                    },
                ));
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
