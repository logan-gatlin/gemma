mod gamepad;
mod midi;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

const FULL: usize = 65_536;
const SURE: f64 = 0.05;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Watched {
    pub controls: BTreeSet<String>,
    pub fresh: BTreeSet<String>,
}

impl Watched {
    pub(crate) fn update(&mut self, next: Self) {
        self.controls = next.controls;
        self.fresh.extend(next.fresh);
        self.fresh.retain(|control| self.controls.contains(control));
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct News(pub String, pub Value, pub Option<String>);

type Wake = Box<dyn Fn() + Send>;
type Learned = Box<dyn FnOnce(String) + Send>;

struct Learning {
    from: HashMap<String, Value>,
    learned: Learned,
}

#[derive(Default)]
struct State {
    closed: bool,
    playing: bool,
    watched: BTreeSet<String>,
    learning: Option<Learning>,
    last: HashMap<String, Value>,
    troubles: HashMap<String, String>,
    told: HashMap<String, (Value, Option<String>)>,
    news: Vec<News>,
    wake: Option<Wake>,
    started: HashSet<fn(Arc<Shared>)>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    turned: Condvar,
}

struct Owner {
    shared: Arc<Shared>,
    real: bool,
}

#[derive(Clone)]
pub struct Devices(Arc<Owner>);

pub fn part_and_device(control: &str) -> (&str, Option<&str>) {
    match control.split_once(" on ") {
        Some((part, device)) => (part, Some(device)),
        None => (control, None),
    }
}

fn stays(part: &str) -> bool {
    part.starts_with(midi::KNOB) || part.starts_with(midi::WHEEL)
}

impl State {
    fn wants(&self, gamepad: bool) -> BTreeSet<String> {
        let watched = self.watched.iter().filter(|_| self.playing);
        let devices = watched.filter_map(|control| {
            let (part, device) = part_and_device(control);
            device.filter(|_| gamepad::knows(part) == gamepad)
        });
        devices.map(str::to_owned).collect()
    }

    fn tell(&mut self, control: &str) {
        if !self.playing || !self.watched.contains(control) {
            return;
        }
        let value = self.last.get(control).cloned().unwrap_or_default();
        let now = (value, self.trouble(control));
        if self.told.get(control) == Some(&now)
            || now == (Value::Null, None) && !self.told.contains_key(control)
        {
            return;
        }
        self.told.insert(control.to_owned(), now.clone());
        self.report(News(control.to_owned(), now.0, now.1));
    }

    fn trouble(&self, control: &str) -> Option<String> {
        let (_, device) = part_and_device(control);
        self.troubles.get(device?).cloned()
    }

    fn report(&mut self, news: News) {
        let first = self.news.is_empty();
        if self.news.len() < FULL {
            self.news.push(news);
        }
        if first && let Some(wake) = &self.wake {
            wake();
        }
    }

    fn tell_all(&mut self) {
        for control in self.watched.clone() {
            self.tell(&control);
        }
    }

    fn learn(&mut self, control: &str, value: f64) {
        let Some(learning) = &mut self.learning else {
            return;
        };
        let (part, _) = part_and_device(control);
        let sure = if !stays(part) {
            value.abs() > 0.5
        } else if let Some(from) = learning.from.get(control).and_then(Value::as_f64) {
            (value - from).abs() >= SURE
        } else {
            learning.from.insert(control.to_owned(), json!(value));
            value == 1.
        };
        if sure {
            self.learned(control);
        }
    }

    fn learned(&mut self, control: &str) {
        if let Some(learning) = self.learning.take() {
            (learning.learned)(control.to_owned());
        }
    }

    fn touch(&mut self, control: &str, value: Value) {
        if self.last.get(control) == Some(&value) {
            return;
        }
        if let Some(value) = value.as_f64() {
            self.learn(control, value);
        }
        self.last.insert(control.to_owned(), value);
        self.tell(control);
    }

    fn turn(&mut self, control: &str, by: f64) {
        self.learned(control);
        if self.playing && self.watched.contains(control) {
            let trouble = self.trouble(control);
            self.report(News(control.to_owned(), json!({ "by": by }), trouble));
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn touch(&self, device: &str, part: &str, value: f64) {
        self.state()
            .touch(&format!("{part} on {device}"), json!(value));
    }

    fn trouble(&self, device: &str, trouble: Option<String>) {
        let mut state = self.state();
        if state.troubles.get(device) == trouble.as_ref() {
            return;
        }
        match trouble {
            Some(trouble) => state.troubles.insert(device.to_owned(), trouble),
            None => state.troubles.remove(device),
        };
        state.tell_all();
    }

    fn release(&self, device: Option<&str>) {
        let mut state = self.state();
        let held = state.last.iter().filter(|(control, value)| {
            let (part, on) = part_and_device(control);
            on == device && !stays(part) && value.as_f64().is_some_and(|value| value != 0.)
        });
        for control in held.map(|(control, _)| control.clone()).collect::<Vec<_>>() {
            state.touch(&control, json!(0));
        }
    }

    fn needed(&self, gamepad: bool, open: bool, patience: Duration) -> Option<Need> {
        let mut state = self.state();
        if open {
            let wait = self.turned.wait_timeout(state, patience);
            state = wait.unwrap_or_else(PoisonError::into_inner).0;
        }
        while !state.closed && !open {
            if state.learning.is_some() || !state.wants(gamepad).is_empty() {
                break;
            }
            let wait = self.turned.wait(state);
            state = wait.unwrap_or_else(PoisonError::into_inner);
        }
        (!state.closed).then(|| Need {
            devices: state.wants(gamepad),
            all: state.learning.is_some(),
        })
    }
}

struct Need {
    devices: BTreeSet<String>,
    all: bool,
}

impl Need {
    fn is(&self, device: &str) -> bool {
        self.all || self.devices.contains(device)
    }

    fn nothing(&self) -> bool {
        !self.all && self.devices.is_empty()
    }
}

fn absent(device: &str) -> Option<String> {
    Some(format!("{device} is not connected."))
}

fn unlike(name: String, taken: impl Fn(&str) -> bool) -> String {
    let names = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} {i}")));
    names.into_iter().find(|name| !taken(name)).unwrap_or(name)
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.shared.state().closed = true;
        self.shared.turned.notify_all();
    }
}

impl Devices {
    pub fn new(real: bool) -> Self {
        let shared = Arc::default();
        Self(Arc::new(Owner { shared, real }))
    }

    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let Owner { shared, real } = &*self.0;
        let mut state = shared.state();
        let result = change(&mut state);
        for (gamepad, serve) in [(false, midi::serve as fn(_)), (true, gamepad::serve)] {
            let needed = state.learning.is_some() || !state.wants(gamepad).is_empty();
            if *real && needed && state.started.insert(serve) {
                let shared = shared.clone();
                let thread = std::thread::Builder::new().name("gemma-devices".into());
                if thread.spawn(move || serve(shared)).is_err() {
                    state.started.remove(&serve);
                }
            }
        }
        drop(state);
        shared.turned.notify_all();
        result
    }

    pub fn on_news(&self, wake: impl Fn() + Send + 'static) {
        let mut state = self.0.shared.state();
        if !state.news.is_empty() {
            wake();
        }
        state.wake = Some(Box::new(wake));
    }

    pub fn play(&self, playing: bool) {
        if self.0.shared.state().playing == playing {
            return;
        }
        self.change(|state| {
            state.playing = playing;
            state.news.clear();
            state.tell_all();
        });
    }

    pub fn watch(&self, watched: Watched) {
        self.change(|state| {
            state.watched = watched.controls;
            let kept = |control: &String| {
                state.watched.contains(control) && !watched.fresh.contains(control)
            };
            state.told.retain(|control, _| kept(control));
            state.tell_all();
        });
    }

    pub fn learn(&self, learned: impl FnOnce(String) + Send + 'static) {
        self.change(|state| {
            state.learning = Some(Learning {
                from: state.last.clone(),
                learned: Box::new(learned),
            });
        });
    }

    pub fn stop_learning(&self) {
        self.change(|state| state.learning = None);
    }

    pub fn takes(&self, control: &str) -> bool {
        let state = self.0.shared.state();
        state.playing && state.watched.contains(control)
    }

    pub fn touch(&self, control: &str, value: Value) {
        self.0.shared.state().touch(control, value);
    }

    pub fn turn(&self, control: &str, by: f64) {
        self.0.shared.state().turn(control, by);
    }

    pub fn let_go(&self) {
        self.0.shared.release(None);
    }

    pub fn last(&self, control: &str) -> Option<Value> {
        self.0.shared.state().last.get(control).cloned()
    }

    pub fn news(&self) -> Vec<News> {
        std::mem::take(&mut self.0.shared.state().news)
    }
}
