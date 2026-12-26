mod gamepad;
mod midi;
mod osc;
mod serial;
#[cfg(test)]
mod tests;
mod udp;

use crate::bun::program;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    net::UdpSocket,
    process::Command,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LOOK: Duration = Duration::from_secs(1);
const PAGE: &str = "Page value ";
const FULL: usize = 65_536;
const MOST: usize = 1 << 24;
const SURE: f64 = 0.05;
const ROUNDS: usize = 4;
const PRESSES: usize = 3;
const QUICK: Duration = Duration::from_millis(100);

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

pub type Driven = BTreeMap<String, Value>;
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
    Serial,
    SerialOut,
    UdpOut,
}

type Serve = fn(Arc<Shared>);

const KINDS: [(Kind, Serve); 6] = [
    (Kind::Midi, midi::serve),
    (Kind::Gamepad, gamepad::serve),
    (Kind::Osc, osc::serve),
    (Kind::MidiOut, midi::serve_out),
    (Kind::Serial, serial::serve),
    (Kind::UdpOut, udp::serve),
];

fn kind(part: &str, device: &str) -> Kind {
    if device.starts_with(osc::PORT) {
        Kind::Osc
    } else if part.starts_with(serial::LINE) {
        Kind::Serial
    } else if gamepad::knows(part) {
        Kind::Gamepad
    } else {
        Kind::Midi
    }
}

fn place(control: &str) -> Option<(Kind, String)> {
    let line = line(control).map(|(kind, name)| match kind {
        Kind::Serial if control.starts_with(TO) => (Kind::SerialOut, name),
        kind => (kind, name),
    });
    line.or_else(|| {
        let (part, device) = part_and_device(control);
        Some((kind(part, device?), device?.to_owned()))
    })
}

fn line(control: &str) -> Option<(Kind, String)> {
    let (scheme, name) = control.split_once(':')?;
    let kind = match scheme {
        "midi" => Kind::Midi,
        "to midi" => Kind::MidiOut,
        "pad" => Kind::Gamepad,
        "serial" | "to serial" => return Some((Kind::Serial, serial::wire(name)?.0.to_owned())),
        "udp" => return Some((Kind::Osc, format!("{}{name}", osc::PORT))),
        "to udp" => Kind::UdpOut,
        _ => return None,
    };
    Some((kind, name.to_owned()))
}

#[derive(Default)]
struct State {
    closed: bool,
    playing: bool,
    stale: usize,
    watched: BTreeSet<String>,
    learning: Option<Learning>,
    last: HashMap<String, Value>,
    driven: Driven,
    held: Vec<String>,
    outs: HashMap<String, midi::Out>,
    sockets: BTreeMap<String, UdpSocket>,
    saying: HashMap<String, Vec<(Vec<u8>, bool)>>,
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
}

#[derive(Clone)]
pub struct Devices(Arc<Owner>);

pub fn part_and_device(control: &str) -> (&str, Option<&str>) {
    match control
        .split_once(" on ")
        .filter(|_| !control.starts_with(PAGE))
    {
        Some((part, device)) => (part, Some(device)),
        None => (control, None),
    }
}

fn part_and_goal(control: &str) -> Option<(&str, &str)> {
    control
        .split_once(" to ")
        .filter(|_| !control.starts_with(PAGE))
}

fn stays(part: &str) -> bool {
    part.starts_with(midi::KNOB) || part.starts_with(midi::WHEEL) || part.starts_with('/')
}

fn step(value: &Value) -> Option<f64> {
    value.get("by")?.as_f64()
}

impl State {
    fn goals(&self) -> impl Iterator<Item = (&str, &str, &Value)> {
        let driven = self
            .driven
            .iter()
            .filter(|_| self.playing && self.stale == 0);
        driven.filter_map(|(control, value)| {
            let (part, goal) = part_and_goal(control)?;
            Some((part, goal, value))
        })
    }

    fn wants(&self, wanted: Kind) -> Need {
        let watched = self.watched.iter().filter(|_| self.playing);
        let lines = watched.clone().filter_map(|control| line(control));
        let lines = lines.filter(|(kind, _)| *kind == wanted);
        let lines = lines.map(|(_, name)| name);
        if wanted == Kind::MidiOut {
            let midi = |(part, _, _): &(&str, &str, &Value)| !part.starts_with(serial::LINE);
            let goals = self.goals().filter(midi);
            return Need {
                devices: goals
                    .map(|(_, goal, _)| goal.to_owned())
                    .chain(lines)
                    .collect(),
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
        let devices = watched
            .filter(|control| line(control).is_none())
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
            devices: devices
                .map(|(_, device)| device.to_owned())
                .chain(lines)
                .collect(),
            all: asked.is_some_and(Option::is_none) && wanted != Kind::Osc,
        }
    }

    fn tell(&mut self, control: &str) {
        let now = if !self.playing {
            return;
        } else if self.watched.contains(control) {
            let value = self.last.get(control).cloned().unwrap_or_default();
            (value, self.trouble(control))
        } else if let Some((part, goal)) =
            part_and_goal(control).filter(|_| self.driven.contains_key(control))
        {
            let serial = part.starts_with(serial::LINE);
            let kind = [Kind::MidiOut, Kind::SerialOut][usize::from(serial)];
            let trouble = self.troubles.get(&(kind, goal.to_owned())).cloned();
            (Value::Null, trouble)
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
        self.watched
            .iter()
            .any(|name| part_and_device(name).1 == Some(device))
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
            }
        } else if let Some(socket) = self.sockets.get(name(udp::OUT)) {
            if !udp::send(socket, &messages) {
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
        self.show();
    }

    fn rest(&mut self) {
        self.saying.clear();
        self.outs.values_mut().for_each(midi::Out::rest);
    }

    fn report(&mut self, news: News) {
        let full = self.news.len() >= FULL;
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
        let controls = self.watched.iter().chain(self.driven.keys());
        for control in controls.cloned().collect::<Vec<_>>() {
            self.tell(&control);
        }
    }

    fn show(&mut self) {
        let mut outs = std::mem::take(&mut self.outs);
        for (name, out) in &mut outs {
            let wanted = self.goals().filter(|(_, goal, _)| goal == name);
            for part in out.show(wanted.map(|(part, _, value)| (part, value))) {
                self.sent(format!("{part} to {name}"));
            }
        }
        self.outs = outs;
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
        if !named || of.is_some() && of.as_deref() != device || part.starts_with(serial::LINE) {
            return;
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
        if control.starts_with('/') && !self.watched.contains(control) {
            return;
        }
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
    let done = Command::new(program("gemma-live")).args(words).output();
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

pub fn choose_screen() -> Result<Option<String>, String> {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let key = format!("{:x}", since.unwrap_or_default().as_nanos());
    let kind = live(&["ask", &key])?;
    Ok((!kind.is_empty()).then(|| format!("{kind}#{key}")))
}

impl Drop for Owner {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.closed = true;
        let outs = std::mem::take(&mut state.outs);
        drop(state);
        drop(outs);
        self.shared.turned.notify_all();
    }
}

const POINTER: &str = "Pointer";
const AT: &str = "pointer:";
const KEYS: &str = "key:";

impl Devices {
    pub fn new(real: bool) -> Self {
        let shared: Arc<Shared> = Arc::default();
        shared.state().set(KEYS, Some(json!([])));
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
            for News(control, ..) in std::mem::take(&mut state.news) {
                state.told.remove(&control);
            }
            state.tell_all();
            state.stale = if state.news.is_empty() { 0 } else { ROUNDS };
            state.show();
            if !playing {
                state.rest();
            }
        });
    }

    pub fn watch(&self, watched: Watched) {
        self.change(|state| {
            state.watched = watched.controls;
            state
                .last
                .retain(|name, _| !name.starts_with('/') || state.watched.contains(name));
            let kept = |control: &String| {
                state.watched.contains(control) && !watched.fresh.contains(control)
                    || state.driven.contains_key(control)
            };
            state.told.retain(|control, _| kept(control));
            let wanted = |address: &String| state.watched.contains(&towards(address));
            state.saying.retain(|address, _| wanted(address));
            state.tell_all();
        });
    }

    pub fn drive(&self, driven: Vec<Driven>, steps: usize, settled: bool) {
        if driven.is_empty() && self.0.shared.state().stale == 0 {
            return;
        }
        self.change(|state| {
            let settled = settled && state.news.is_empty();
            state.stale = if settled {
                0
            } else {
                state.stale.saturating_sub(steps)
            };
            state.show();
            for now in driven {
                state.driven = now;
                state.show();
            }
            let kept = |control: &String| {
                state.watched.contains(control) || state.driven.contains_key(control)
            };
            state.told.retain(|control, _| kept(control));
            state.tell_all();
        });
    }

    pub fn say(&self, said: Vec<Said>) {
        let mut state = self.0.shared.state();
        said.into_iter().for_each(|said| state.say(said));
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

    pub fn point(&self, [x, y]: [f64; 2], down: bool, [width, height]: [f64; 2]) {
        let mut state = self.0.shared.state();
        state.touch(POINTER, json!([x, y, down, width, height]));
        let at = json!({"x":x,"y":y,"down":down,"wheel":0,"width":width,"height":height});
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
        std::mem::take(&mut state.news)
    }

    pub fn sent(&self) -> BTreeSet<String> {
        std::mem::take(&mut self.0.shared.state().sent)
    }
}
