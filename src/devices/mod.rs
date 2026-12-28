mod gamepad;
mod lights;
mod midi;
mod networks;
mod osc;
mod serial;
#[cfg(test)]
mod tests;
mod udp;

pub use midi::send::command as midi_clock;
use midi::send::{Output, Pace, Score};
pub use udp::ways;

use crate::bun::helper;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const LOOK: Duration = Duration::from_secs(1);
const FULL: usize = 65_536;
const MOST: usize = 1 << 24;
const SURE: f64 = 0.05;
const PRESSES: usize = 3;
const QUICK: Duration = Duration::from_millis(100);
const PARTING: Duration = Duration::from_millis(500);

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

pub type Said = (String, Vec<Vec<u8>>, bool);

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
    bytes: usize,
    presses: HashMap<String, (Instant, usize)>,
    learned: Learned,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Kind {
    Midi,
    Gamepad,
    Osc,
    MidiOut,
    ClockOut,
    Serial,
    SerialOut,
    UdpOut,
    Lights,
    Networks,
}

type Serve = fn(Arc<Shared>);

const KINDS: [(Kind, Serve); 7] = [
    (Kind::Midi, midi::serve),
    (Kind::Gamepad, gamepad::serve),
    (Kind::Osc, osc::serve),
    (Kind::MidiOut, midi::serve_out),
    (Kind::Serial, serial::serve),
    (Kind::UdpOut, udp::serve),
    (Kind::Networks, networks::serve),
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

fn place(control: &str) -> Option<(Kind, String)> {
    line(control).map(|(kind, name)| match kind {
        Kind::Serial if control.starts_with(TO) => (Kind::SerialOut, name),
        kind => (kind, name),
    })
}

fn line(control: &str) -> Option<(Kind, String)> {
    let (scheme, name) = control.split_once(':')?;
    let kind = match scheme {
        "midi" | "clock" => Kind::Midi,
        "to midi" => Kind::MidiOut,
        "to clock" => Kind::ClockOut,
        "pad" => Kind::Gamepad,
        "serial" | "to serial" => return Some((Kind::Serial, serial::wire(name)?.0.to_owned())),
        "udp" => return Some((Kind::Osc, format!("{}{name}", osc::PORT))),
        "to udp" => Kind::UdpOut,
        "to lights" => Kind::Lights,
        "networks" => Kind::Networks,
        _ => return None,
    };
    Some((kind, name.to_owned()))
}

#[derive(Default)]
struct State {
    closed: bool,
    playing: bool,
    watched: BTreeSet<String>,
    learning: Option<Learning>,
    last: HashMap<String, Value>,
    held: Vec<String>,
    pads: Option<Vec<String>>,
    outs: HashMap<String, midi::Out>,
    readers: HashMap<String, (midi::send::Reservation, midi::Follow)>,
    clocks: HashMap<String, Output>,
    sockets: BTreeMap<String, udp::Line>,
    saying: HashMap<String, Vec<(Vec<u8>, bool)>>,
    visit: Option<u64>,
    heaps: HashMap<String, usize>,
    troubles: HashMap<(Kind, String), String>,
    told: HashMap<String, (Value, Option<String>)>,
    news: Vec<News>,
    sent: BTreeSet<String>,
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
    id: u64,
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
        let lines = watched.clone().filter_map(|control| line(control));
        let lines = lines.filter(|(kind, _)| *kind == wanted);
        let lines = lines.map(|(_, name)| name);
        if matches!(wanted, Kind::MidiOut | Kind::UdpOut) {
            return Need {
                devices: lines.collect(),
                all: false,
            };
        }
        if wanted == Kind::Serial {
            return Need {
                devices: serial::wanted(self).into_keys().collect(),
                all: false,
            };
        }
        let asked = self.learning.as_ref().map(|learning| &learning.wish.device);
        let chosen = asked
            .into_iter()
            .flatten()
            .filter(|name| kind("", name) == wanted);
        Need {
            devices: lines.chain(chosen.cloned()).collect(),
            all: asked.is_some_and(Option::is_none) && wanted != Kind::Osc,
        }
    }

    fn tell(&mut self, control: &str) {
        let now = if !self.playing {
            return;
        } else if self.watched.contains(control) {
            let value = self.last.get(control).cloned().unwrap_or_default();
            (value, self.trouble(control))
        } else {
            return;
        };
        if self.told.get(control) == Some(&now)
            || now == (Value::Null, None) && !self.told.contains_key(control)
        {
            return;
        }
        self.told.insert(control.to_owned(), now.clone());
        self.report(News(control.to_owned(), now.0, now.1));
    }

    fn trouble(&self, control: &str) -> Option<String> {
        self.troubles.get(&place(control)?).cloned()
    }

    fn fault(&mut self, kind: Kind, device: &str, trouble: Option<String>) {
        let place = (kind, device.to_owned());
        if self.troubles.get(&place) == trouble.as_ref() {
            return;
        }
        match trouble {
            Some(trouble) => self.troubles.insert(place, trouble),
            None => self.troubles.remove(&place),
        };
        let mut saying = std::mem::take(&mut self.saying);
        saying.retain(|address, _| self.trouble(&towards(address)).is_none());
        self.saying = saying;
        self.tell_all();
    }

    fn hears(&mut self, device: &str, bytes: usize) -> bool {
        if let Some(learning) = &mut self.learning
            && learning
                .wish
                .device
                .as_deref()
                .is_none_or(|name| name == device)
        {
            if learning.bytes + bytes > MOST {
                learning.from.retain(|name, _| !name.starts_with('/'));
                learning.bytes = 0;
            }
            learning.bytes += bytes;
            return true;
        }
        false
    }

    fn set(&mut self, line: &str, value: Option<Value>) {
        if self.last.get(line) == value.as_ref() {
            return;
        }
        match value {
            Some(value) => self.last.insert(line.to_owned(), value),
            None => self.last.remove(line),
        };
        self.tell(line);
    }

    fn came(&mut self, line: &str, message: &[u8]) {
        if !self.playing || !self.watched.contains(line) {
            return;
        }
        let heap = self.heaps.entry(line.to_owned()).or_default();
        let before = std::mem::replace(heap, *heap + message.len() + 64);
        if before > MOST {
            return;
        }
        let news = if *heap > MOST {
            let trouble = format!("More came from {line} than Gemma could keep");
            News(line.to_owned(), Value::Null, Some(trouble))
        } else {
            News(line.to_owned(), json!(message), None)
        };
        self.add(news);
    }

    fn say(&mut self, (address, messages, more): Said) {
        if !self.playing || self.trouble(&towards(&address)).is_some() {
            return;
        }
        let name = |scheme| address.strip_prefix(scheme).unwrap_or_default();
        if let Some(out) = self.outs.get_mut(name(midi::IN)) {
            if !out.say(&messages) {
                self.fault(Kind::MidiOut, name(midi::IN), slow(name(midi::IN)));
            } else if self.wake.is_some() {
                for message in messages.iter().filter(|message| {
                    message.len() >= 2 && matches!(message[0] >> 4, 8 | 9 | 11 | 13 | 14)
                }) {
                    self.sent(format!("{} to {}", midi::part_of(message), name(midi::IN)));
                }
            }
        } else if let Some(line) = self.sockets.get(name(udp::OUT)) {
            if !udp::send(line, &messages) {
                self.sockets.remove(name(udp::OUT));
            }
        } else {
            let waiting = self.saying.entry(address.clone()).or_default();
            waiting.retain(|(_, event)| more || *event);
            waiting.extend(messages.into_iter().map(|message| (message, more)));
            let size: usize = waiting.iter().map(|(message, _)| message.len()).sum();
            let full = (size > MOST).then_some(address);
            if let Some((kind, name)) = full.and_then(|address| place(&towards(&address))) {
                self.fault(kind, &name, slow(&name));
            }
        }
    }

    fn waiting(&mut self, address: &str) -> Vec<Vec<u8>> {
        let waiting = self.saying.remove(address).unwrap_or_default();
        waiting.into_iter().map(|(message, _)| message).collect()
    }

    fn flush(&mut self, address: String) {
        let waiting = self.waiting(&address);
        self.say((address, waiting, true));
    }

    fn join(&mut self, name: &str, out: midi::Out) {
        self.outs.insert(name.to_owned(), out);
        self.flush(format!("{}{name}", midi::IN));
    }

    fn rest(&mut self) {
        self.saying.clear();
        self.clocks.clear();
        self.outs.values_mut().for_each(midi::Out::rest);
    }

    fn report(&mut self, news: News) {
        let full = self.news.len() >= FULL || news.0.starts_with(lights::OUT);
        let mut old = self.news.iter_mut().rev().filter(|_| full);
        match old.find(|old| old.0 == news.0) {
            Some(old) => *old = news,
            None => self.add(news),
        }
    }

    fn add(&mut self, news: News) {
        let first = self.news.is_empty();
        self.news.push(news);
        if first && let Some(wake) = &self.wake {
            wake();
        }
    }

    fn sent(&mut self, control: String) {
        let first = self.sent.is_empty();
        self.sent.insert(control);
        if first && let Some(wake) = &self.wake {
            wake();
        }
    }

    fn tell_all(&mut self) {
        let controls = self.watched.iter();
        for control in controls.cloned().collect::<Vec<_>>() {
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
        if part.starts_with('/') && of.is_none() {
            let first = value.get(0).unwrap_or(value);
            if !first.is_number() && !first.is_boolean() {
                return;
            }
        }
        let before = learning.from.get(control);
        let full = control
            .strip_prefix(midi::ENDLESS)
            .map(|rest| format!("{}{rest}", midi::KNOB))
            .filter(|knob| self.last.get(knob) == Some(&json!(1.)));
        if let Some(knob) = full {
            let (at, count) = learning
                .presses
                .entry(knob.clone())
                .or_insert((Instant::now(), 0));
            let again = before == Some(value);
            if at.elapsed() > QUICK || !again {
                (*at, *count) = (Instant::now(), if again { *count } else { 0 } + 1);
                if *count == PRESSES {
                    return self.learned(&knob);
                }
                learning.from.insert(control.to_owned(), value.clone());
                return;
            }
        }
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
        self.learned(control);
    }

    fn learned(&mut self, control: &str) {
        let (part, _) = part_and_device(control);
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
        if !control.starts_with('/') && step(&value).is_none() {
            self.last.insert(control.to_owned(), value);
        }
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn touch(&self, device: &str, part: &str, value: Value) {
        self.state().touch(&format!("{part} on {device}"), value);
    }

    fn trouble(&self, kind: Kind, device: &str, trouble: Option<String>) {
        let mut state = self.state();
        if kind == Kind::Serial {
            state.fault(Kind::SerialOut, device, trouble.clone());
        }
        state.fault(kind, device, trouble);
    }

    fn release(&self, device: Option<(Kind, &str)>) {
        let mut state = self.state();
        let held = state.last.iter().filter_map(|(control, value)| {
            let (part, on) = part_and_device(control);
            let on = on.map(|on| (kind(part, on), on));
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

    fn requests(&self, kind: Kind, interval: Duration) -> impl Iterator<Item = Need> {
        let mut busy = false;
        std::iter::from_fn(move || {
            let mut state = self.state();
            if busy && !state.closed && !interval.is_zero() {
                let wait = self.turned.wait_timeout(state, interval);
                state = wait.unwrap_or_else(PoisonError::into_inner).0;
            }
            while !state.closed {
                let need = state.wants(kind);
                if busy || !need.nothing() {
                    busy = !need.nothing();
                    return Some(need);
                }
                state = self
                    .turned
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            None
        })
    }

    fn opened<T>(&self, kind: Kind, name: &str, result: Result<T, String>) -> Option<T> {
        self.trouble(kind, name, result.as_ref().err().cloned());
        result.ok()
    }
}

struct Need {
    devices: BTreeSet<String>,
    all: bool,
}

impl Need {
    fn scout<T>(&self, open: &mut Option<T>, start: impl FnOnce() -> Option<T>) {
        if self.nothing() {
            *open = None;
        } else if open.is_none() {
            *open = start();
        }
    }

    fn missing<T>(
        mut self,
        open: &mut BTreeMap<String, T>,
        valid: impl Fn(&str, &T) -> bool,
        close: impl Fn(&str, &T),
    ) -> BTreeSet<String> {
        open.retain(|name, line| {
            let keep = valid(name, line) && (self.devices.remove(name) || self.all);
            if !keep {
                close(name, line);
            }
            keep
        });
        self.devices
    }

    fn is(&self, device: &str) -> bool {
        self.all || self.devices.contains(device)
    }

    fn nothing(&self) -> bool {
        !self.all && self.devices.is_empty()
    }
}

const TO: &str = "to ";

fn towards(goal: &str) -> String {
    format!("{TO}{goal}")
}

fn taken(name: &str) -> String {
    format!("{name} could not be opened. Another program may be using it.")
}

fn absent(device: &str) -> Option<String> {
    Some(format!("{device} is not connected."))
}

fn slow(device: &str) -> Option<String> {
    Some(format!(
        "{device} is too slow for all that is written to it."
    ))
}

fn unlike(name: String, taken: impl Fn(&str) -> bool) -> String {
    let names = std::iter::once(name.clone()).chain((2..).map(|i| format!("{name} {i}")));
    names.into_iter().find(|name| !taken(name)).unwrap_or(name)
}

pub fn end() {
    lights::end();
}

pub fn midi_inputs() -> Vec<String> {
    midi::inputs()
}

pub fn midi_outputs() -> Vec<String> {
    midi::outputs()
}

pub fn serial_ports() -> Vec<String> {
    serial::names().into_keys().collect()
}

fn live(words: &[&str]) -> Result<String, String> {
    let done = helper("gemma-live").args(words).output();
    let done = done.map_err(|_| {
        "Gemma's program for cameras and screens, gemma-live, is missing.".to_owned()
    })?;
    let told = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    match (done.status.success(), told(&done.stderr)) {
        (true, _) => Ok(told(&done.stdout)),
        (_, trouble) if trouble.lines().count() == 1 => Err(trouble),
        _ => Err("PipeWire was not found on this computer.".into()),
    }
}

pub fn cameras() -> Vec<String> {
    let names = live(&["cameras"]).unwrap_or_default();
    serde_json::from_str(&names).unwrap_or_default()
}

pub fn choose_screen(
    project: &std::path::Path,
    address: &str,
    position: Option<[i32; 2]>,
) -> Result<bool, String> {
    let project = project.to_str().ok_or("The project has no name.")?;
    let address = crate::address::unescape(address);
    let chosen = live(&["ask", project, &address, &json!(position).to_string()])?;
    Ok(!chosen.is_empty())
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.close();
    }
}

impl Owner {
    fn close(&self) {
        let mut state = self.shared.state();
        if state.closed {
            return;
        }
        state.closed = true;
        if self.real {
            lights::listen(self.id, &self.shared, &mut state);
        }
        state.clocks.clear();
        let outs = std::mem::take(&mut state.outs);
        drop(state);
        drop(outs);
        self.shared.turned.notify_all();
        lights::leave(self.id);
    }
}

const AT: &str = "mouse:";
const KEYS: &str = "key:";

impl Devices {
    pub fn new(real: bool) -> Self {
        let shared: Arc<Shared> = Arc::default();
        shared.state().set(KEYS, Some(json!([])));
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let id = COUNT.fetch_add(1, Ordering::Relaxed);
        Self(Arc::new(Owner { shared, real, id }))
    }

    pub fn shared(&self, address: &str) {
        let key = crate::address::unescape(address).into_owned();
        self.0.shared.state().report(News(key, Value::Null, None));
    }

    pub fn gamepads(&self) -> Vec<String> {
        let seen = self.0.shared.state().pads.clone();
        seen.unwrap_or_else(|| {
            if self.0.real {
                gamepad::names()
            } else {
                Vec::new()
            }
        })
    }

    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let Owner { shared, real, .. } = &*self.0;
        let mut state = shared.state();
        let result = change(&mut state);
        if *real {
            lights::listen(self.0.id, shared, &mut state);
        }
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
            for News(control, ..) in std::mem::take(&mut state.news) {
                state.told.remove(&control);
            }
            state.tell_all();
            if !playing {
                for (_, reader) in state.readers.values_mut() {
                    *reader = midi::Follow::default();
                }
                state.rest();
            }
        });
    }

    pub fn watch(&self, watched: Watched) {
        self.change(|state| {
            state.watched = watched.controls;
            state.readers.retain(|line, _| state.watched.contains(line));
            for line in state
                .watched
                .iter()
                .filter(|line| line.starts_with(midi::CLOCK))
            {
                state.readers.entry(line.clone()).or_insert_with(|| {
                    (
                        midi::send::Reservation::new(&line[midi::CLOCK.len()..]),
                        midi::Follow::default(),
                    )
                });
            }
            let kept = |control: &String| {
                state.watched.contains(control) && !watched.fresh.contains(control)
            };
            state.told.retain(|control, _| kept(control));
            let wanted = |address: &String| state.watched.contains(&towards(address));
            state.saying.retain(|address, _| wanted(address));
            state.clocks.retain(|address, _| wanted(address));
            lights::keep(self.0.id, |name| wanted(&format!("{}{name}", lights::OUT)));
            state.tell_all();
        });
    }

    pub fn tempo(&self, said: &mut Vec<Said>, anchor: Instant, origin: f64, rate: f64) {
        let Owner { shared, real, .. } = &*self.0;
        let mut state = shared.state();
        let pace = Pace {
            anchor,
            origin,
            rate,
        };
        let mut latest = BTreeMap::new();
        said.retain(|(address, messages, _)| {
            if !address.starts_with(midi::CLOCK) {
                return true;
            }
            if *real
                && state.playing
                && !state.closed
                && state.watched.contains(&towards(address))
                && let Some(beats) = messages
                    .first()
                    .and_then(|bytes| serde_json::from_slice(bytes).ok())
            {
                latest.insert(address.clone(), Score { beats, pace });
            }
            false
        });
        for (address, output) in &mut state.clocks {
            output.update(latest.remove(address), pace);
        }
        for (address, score) in latest {
            let name = &address[midi::CLOCK.len()..];
            if let Some(output) = Output::start(shared, name, score) {
                state.clocks.insert(address, output);
            } else {
                state.fault(Kind::ClockOut, name, Some(taken(name)));
            }
        }
    }

    pub fn say(&self, said: Vec<Said>) {
        let Owner { shared, real, id } = &*self.0;
        let mut state = shared.state();
        for (address, messages, more) in said {
            let Some(name) = address.strip_prefix(lights::OUT) else {
                state.say((address, messages, more));
                continue;
            };
            if *real && state.watched.contains(&towards(&address)) {
                lights::say(*id, Arc::downgrade(shared), name, messages, state.playing);
            }
        }
    }

    pub fn visit(&self, visit: u64) {
        let mut state = self.0.shared.state();
        if state.playing && state.visit.replace(visit) != Some(visit) {
            lights::front(self.0.id);
        }
    }

    pub fn close(&self) {
        self.0.close();
    }

    pub fn rest(&self) {
        self.0.shared.state().rest();
    }

    pub fn learn(&self, wish: Wish, learned: impl FnOnce(String) + Send + 'static) {
        self.change(|state| {
            state.learning = Some(Learning {
                wish,
                from: state.last.clone(),
                bytes: 0,
                presses: HashMap::new(),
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

    pub fn point(&self, [x, y]: [f64; 2], held: u8, [width, height]: [f64; 2]) {
        let mut state = self.0.shared.state();
        let buttons: Vec<_> = ["Left", "Right", "Middle", "Back", "Forward"]
            .into_iter()
            .enumerate()
            .filter_map(|(i, name)| (held & (1 << i) != 0).then_some(name))
            .collect();
        let at = json!({"x":x,"y":y,"buttons":buttons,"wheel":0,"width":width,"height":height});
        state.set(AT, Some(at));
    }

    pub fn wheel(&self, by: f64) {
        let mut state = self.0.shared.state();
        if state.playing
            && state.watched.contains(AT)
            && let Some(mut at) = state.last.get(AT).cloned()
        {
            at["wheel"] = json!(by);
            state.report(News(AT.into(), at, None));
        }
    }

    pub fn press(&self, key: &str, down: bool) {
        let mut state = self.0.shared.state();
        if state.held.iter().any(|held| held == key) == down {
            return;
        }
        state.held.retain(|held| held != key);
        if down {
            state.held.push(key.to_owned());
        }
        let held = json!(state.held);
        state.set(KEYS, Some(held));
    }

    pub fn let_go(&self) {
        let mut state = self.0.shared.state();
        state.held.clear();
        state.set(KEYS, Some(json!([])));
        drop(state);
        self.0.shared.release(None);
    }

    pub fn last(&self, control: &str) -> Option<Value> {
        self.0.shared.state().last.get(control).cloned()
    }

    pub fn news(&self) -> Vec<News> {
        let mut state = self.0.shared.state();
        state.heaps.clear();
        let mut news = std::mem::take(&mut state.news);
        if state.playing && !state.readers.is_empty() {
            let now = Instant::now();
            let State {
                readers, troubles, ..
            } = &mut *state;
            for (line, (port, reader)) in readers {
                if port.sending() {
                    *reader = midi::Follow::default();
                    news.push(News(line.clone(), json!({"state":"Sending"}), None));
                    continue;
                }
                let mut value = reader.sample(now);
                if let Some(error) = place(line).and_then(|key| troubles.get(&key)) {
                    value["error"] = json!(error);
                }
                news.push(News(line.clone(), value, None));
            }
        }
        news
    }

    pub fn sent(&self) -> BTreeSet<String> {
        std::mem::take(&mut self.0.shared.state().sent)
    }
}
