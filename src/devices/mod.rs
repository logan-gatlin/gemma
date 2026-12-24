mod gamepad;
mod midi;
mod osc;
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

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Wish {
    pub part: Option<String>,
    pub device: Option<String>,
}

struct Learning {
    wish: Wish,
    from: HashMap<String, Value>,
    learned: Learned,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Midi,
    Gamepad,
    Osc,
}

type Serve = fn(Arc<Shared>);

const KINDS: [(Kind, Serve); 3] = [
    (Kind::Midi, midi::serve),
    (Kind::Gamepad, gamepad::serve),
    (Kind::Osc, osc::serve),
];

fn kind(part: &str, device: &str) -> Kind {
    if device.starts_with(osc::PORT) {
        Kind::Osc
    } else if gamepad::knows(part) {
        Kind::Gamepad
    } else {
        Kind::Midi
    }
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
    started: HashSet<Serve>,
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
    part.starts_with(midi::KNOB) || part.starts_with(midi::WHEEL) || part.starts_with('/')
}

fn step(value: &Value) -> Option<f64> {
    value.get("by")?.as_f64()
}

impl State {
    fn wants(&self, wanted: Kind) -> Need {
        let watched = self.watched.iter().filter(|_| self.playing);
        let asked = self.learning.as_ref().map(|learning| &learning.wish.device);
        let devices = watched
            .filter_map(|control| {
                let (part, device) = part_and_device(control);
                Some((part, device?))
            })
            .chain(
                asked
                    .into_iter()
                    .flatten()
                    .map(|device| ("", device.as_str())),
            );
        let devices = devices.filter(|(part, device)| kind(part, device) == wanted);
        Need {
            devices: devices.map(|(_, device)| device.to_owned()).collect(),
            all: asked.is_some_and(Option::is_none) && wanted != Kind::Osc,
        }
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

    fn learn(&mut self, control: &str, value: &Value) {
        let Some(learning) = &mut self.learning else {
            return;
        };
        let (part, device) = part_and_device(control);
        let Wish {
            part: only,
            device: of,
        } = &learning.wish;
        let named = only
            .as_ref()
            .is_none_or(|only| part.starts_with(only.as_str()));
        if !named || of.is_some() && of.as_deref() != device {
            return;
        }
        let before = learning.from.get(control);
        let sure = if step(value).is_some() {
            device.is_none() || before == Some(value)
        } else if part.starts_with('/') {
            let on = *value == json!(true) || value.as_f64() == Some(1.);
            before.map_or(on, |before| before != value)
        } else if let Value::Array(held) = value {
            only.is_some() && !held.is_empty()
        } else if !stays(part) {
            value.as_f64().is_some_and(|value| value.abs() > 0.5)
        } else if let (Some(now), Some(before)) = (value.as_f64(), before.and_then(Value::as_f64)) {
            (now - before).abs() >= SURE && !(midi::may_turn(now) && midi::may_turn(before))
        } else {
            false
        };
        if !sure {
            if step(value).is_some() || before.is_none() {
                learning.from.insert(control.to_owned(), value.clone());
            }
            return;
        }
        if let Some(learning) = self.learning.take() {
            let whole = learning.wish.device.is_none();
            (learning.learned)(if whole { control } else { part }.to_owned());
        }
    }

    fn touch(&mut self, control: &str, value: Value) {
        if self.last.get(control) == Some(&value) {
            return;
        }
        self.learn(control, &value);
        if step(&value).is_some() {
            if self.playing && self.watched.contains(control) {
                let trouble = self.trouble(control);
                self.report(News(control.to_owned(), value, trouble));
            }
            return;
        }
        self.last.insert(control.to_owned(), value);
        self.tell(control);
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn touch(&self, device: &str, part: &str, value: Value) {
        self.state().touch(&format!("{part} on {device}"), value);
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
        let held = state.last.iter().filter_map(|(control, value)| {
            let (part, on) = part_and_device(control);
            let rest = match value {
                Value::Number(_) if !stays(part) => json!(0),
                Value::Array(_) if part.starts_with(midi::NOTES) => json!([]),
                _ => return None,
            };
            (on == device).then(|| (control.clone(), rest))
        });
        for (control, rest) in held.collect::<Vec<_>>() {
            state.touch(&control, rest);
        }
    }

    fn needed(&self, kind: Kind, open: bool, patience: Duration) -> Option<Need> {
        let mut state = self.state();
        if open {
            let wait = self.turned.wait_timeout(state, patience);
            state = wait.unwrap_or_else(PoisonError::into_inner).0;
        }
        while !state.closed && !open {
            if !state.wants(kind).nothing() {
                break;
            }
            let wait = self.turned.wait(state);
            state = wait.unwrap_or_else(PoisonError::into_inner);
        }
        (!state.closed).then(|| state.wants(kind))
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
        for (kind, serve) in KINDS {
            let needed = !state.wants(kind).nothing();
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

    pub fn learn(&self, wish: Wish, learned: impl FnOnce(String) + Send + 'static) {
        self.change(|state| {
            state.learning = Some(Learning {
                wish,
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
