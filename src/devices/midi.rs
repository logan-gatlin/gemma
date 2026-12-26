use super::{Kind, MOST, Shared, absent, taken, unlike};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort, MidiOutput, MidiOutputPort};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, Instant},
};

pub const KNOB: &str = "Knob ";
pub const ENDLESS: &str = "Endless knob ";
pub const NOTES: &str = "Notes";
pub const IN: &str = "midi:";
const PITCH_BEND: &str = "Pitch bend";
const KEY_PRESSURE: &str = "Key pressure";
pub const WHEEL: &str = "Modulation wheel";
const LOOK: Duration = Duration::from_secs(1);
const LAST: Duration = Duration::from_millis(250);
const NAMES: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];

#[derive(Default)]
pub struct Keys {
    held: BTreeMap<u8, Vec<(u8, f64)>>,
    signed: BTreeSet<(u8, u8)>,
}

impl Keys {
    pub fn read(&mut self, message: &[u8]) -> Vec<(String, Value)> {
        let Some((&status, data)) = message.split_first() else {
            return Vec::new();
        };
        let channel = (status & 15) + 1;
        let whole = |value: u8| json!(f64::from(value) / 127.);
        let mut parts = match (status >> 4, data) {
            (8, [note, ..]) | (9, [note, 0, ..]) => self.turn(channel, *note, None),
            (9, [note, velocity, ..]) => {
                self.turn(channel, *note, Some(f64::from(*velocity) / 127.))
            }
            (11, [1, value, ..]) => vec![(WHEEL.into(), whole(*value))],
            (11, [64, value, ..]) => vec![("Sustain pedal".into(), whole(*value))],
            (11, [120 | 123, ..]) => {
                let held = self.held.get(&channel).cloned().unwrap_or_default();
                let off = held
                    .iter()
                    .flat_map(|(note, _)| self.turn(channel, *note, None));
                off.collect()
            }
            (11, [121..=127, ..]) => Vec::new(),
            (11, [knob, value, ..]) => {
                let mut parts = vec![(format!("{KNOB}{knob}"), whole(*value))];
                if let Some(by) = self.step((channel, *knob), *value) {
                    let by = json!({ "by": f64::from(by) / 127. });
                    parts.push((format!("{ENDLESS}{knob}"), by));
                }
                parts
            }
            (13, [value, ..]) => vec![(KEY_PRESSURE.into(), whole(*value))],
            (14, [low, high, ..]) => {
                let bend = f64::from(u16::from(*high) << 7 | u16::from(*low)) - 8192.;
                let reach = if bend > 0. { 8191. } else { 8192. };
                vec![(PITCH_BEND.into(), json!(bend / reach))]
            }
            _ => Vec::new(),
        };
        for (part, _) in &mut parts {
            part.push_str(&on_channel(channel));
        }
        parts
    }

    fn step(&mut self, knob: (u8, u8), code: u8) -> Option<i16> {
        let code = i16::from(code);
        if (1..32).contains(&code) {
            self.signed.insert(knob);
        }
        match code {
            1..=31 => Some(code),
            33..=63 => Some(code - 64),
            65..=95 if self.signed.contains(&knob) => Some(64 - code),
            65..=95 => Some(code - 64),
            96..=127 => Some(code - 128),
            _ => None,
        }
    }

    fn turn(&mut self, channel: u8, note: u8, velocity: Option<f64>) -> Vec<(String, Value)> {
        let held = self.held.entry(channel).or_default();
        held.retain(|(other, _)| *other != note);
        held.extend(velocity.map(|velocity| (note, velocity)));
        let pressed = json!(u8::from(velocity.is_some()));
        vec![(name(note), pressed), (NOTES.into(), json!(held))]
    }
}

fn on_channel(channel: u8) -> String {
    match channel {
        1 => String::new(),
        _ => format!(" (channel {channel})"),
    }
}

pub fn part_of(message: &[u8]) -> String {
    let part = match message[0] >> 4 {
        TURN => format!("{KNOB}{}", message[1]),
        PRESSURE => KEY_PRESSURE.into(),
        BEND => PITCH_BEND.into(),
        _ => NOTES.into(),
    };
    part + &on_channel((message[0] & 15) + 1)
}

pub fn may_turn(place: f64) -> bool {
    matches!((place * 127.).round() as u8, 1..=15 | 49..=79 | 113..=127)
}

fn name(note: u8) -> String {
    let octave = i32::from(note / 12) - 1;
    format!("Note {}{octave}", NAMES[usize::from(note % 12)])
}

pub fn plain(port: &str) -> &str {
    if !cfg!(target_os = "linux") {
        return port;
    }
    let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let port = match port.rsplit_once(' ') {
        Some((name, address))
            if address
                .split_once(':')
                .is_some_and(|(a, b)| number(a) && number(b)) =>
        {
            name
        }
        _ => port,
    };
    port.split_once(':').map_or(port, |(client, _)| client)
}

const OURS: &str = "Gemma";

fn named<P>(ports: impl IntoIterator<Item = (Option<String>, P)>) -> BTreeMap<String, P> {
    let mut found = BTreeMap::new();
    for (name, port) in ports {
        if let Some(name) = name.filter(|name| plain(name) != OURS) {
            let name = unlike(plain(&name).to_owned(), |name| found.contains_key(name));
            found.insert(name, port);
        }
    }
    found
}

fn ports(input: &MidiInput) -> BTreeMap<String, MidiInputPort> {
    let ports = input.ports().into_iter();
    named(ports.map(|port| (input.port_name(&port).ok(), port)))
}

fn ports_out(output: &MidiOutput) -> BTreeMap<String, MidiOutputPort> {
    let ports = output.ports().into_iter();
    named(ports.map(|port| (output.port_name(&port).ok(), port)))
}

pub fn inputs() -> Vec<String> {
    let input = MidiInput::new(OURS).ok();
    let found = input.as_ref().map(ports).unwrap_or_default();
    found.into_keys().collect()
}

pub fn outputs() -> Vec<String> {
    let output = MidiOutput::new(OURS).ok();
    let found = output.as_ref().map(ports_out).unwrap_or_default();
    found.into_keys().collect()
}

fn listener() -> Option<MidiInput> {
    let mut input = MidiInput::new(OURS).ok()?;
    input.ignore(Ignore::ActiveSense);
    Some(input)
}

fn connect(
    shared: &Arc<Shared>,
    name: &str,
    port: &MidiInputPort,
) -> Option<MidiInputConnection<()>> {
    let (shared, device) = (shared.clone(), name.to_owned());
    let (mut keys, line) = (Keys::default(), format!("{IN}{name}"));
    let listen = move |_, message: &[u8], _: &mut ()| {
        shared.state().came(&line, message);
        for (part, value) in keys.read(message) {
            shared.touch(&device, &part, value);
        }
    };
    listener()?.connect(port, "Controls", listen, ()).ok()
}

#[derive(Default)]
pub struct Sent(BTreeMap<(u8, u8), u16>);

impl Sent {
    pub fn next<'a>(&mut self, wanted: impl Iterator<Item = (&'a str, &'a Value)>) -> Vec<Vec<u8>> {
        let mut now = BTreeMap::new();
        for (part, value) in wanted {
            write(part, value, &mut now);
        }
        let before = std::mem::replace(&mut self.0, now);
        let gone = before.keys().filter(|key| !self.0.contains_key(key));
        let offs = gone.filter(|(status, _)| status >> 4 == NOTE);
        let offs = offs.map(|(status, note)| vec![status - 16, *note, 0]);
        let ons = self.0.iter().filter(|((status, first), value)| {
            let old = before.get(&(*status, *first));
            old.is_none() || status >> 4 != NOTE && old != Some(value)
        });
        let ons = ons.map(|(&(status, first), &value)| match status >> 4 {
            BEND => vec![status, (value & 127) as u8, (value >> 7) as u8],
            PRESSURE => vec![status, value as u8],
            _ => vec![status, first, value as u8],
        });
        offs.chain(ons).collect()
    }
}

const PEDAL: u8 = 64;
const OFF: u8 = 8;
const NOTE: u8 = 9;
const TURN: u8 = 11;
const PRESSURE: u8 = 13;
const BEND: u8 = 14;

fn write(part: &str, value: &Value, now: &mut BTreeMap<(u8, u8), u16>) {
    let split = part
        .strip_suffix(')')
        .and_then(|part| part.rsplit_once(" (channel "));
    let (part, channel) = split.unwrap_or((part, "1"));
    let Some(channel) = channel.parse::<u8>().ok().filter(|n| (1..=16).contains(n)) else {
        return;
    };
    let status = |kind: u8| kind << 4 | (channel - 1);
    let small = |n: f64| (n.clamp(0., 1.) * 127.).round() as u16;
    if part == NOTES {
        for held in value.as_array().into_iter().flatten() {
            let (Some(pitch), Some(velocity)) = (held[0].as_f64(), held[1].as_f64()) else {
                continue;
            };
            let pitch = pitch.round();
            if (0. ..128.).contains(&pitch) && velocity > 0. {
                let place = now.entry((status(NOTE), pitch as u8)).or_default();
                *place = small(velocity).max(1).max(*place);
            }
        }
        return;
    }
    let Some(value) = value.as_f64() else { return };
    if part == PITCH_BEND {
        let reach = if value > 0. { 8191. } else { 8192. };
        let bend = 8192. + value.clamp(-1., 1.) * reach;
        now.insert((status(BEND), 0), bend.round() as u16);
    } else if part == KEY_PRESSURE {
        now.insert((status(PRESSURE), 0), small(value));
    } else if let Some(knob) = part.strip_prefix(KNOB).and_then(|n| n.parse().ok())
        && knob < 128
    {
        now.insert((status(TURN), knob), small(value));
    }
}

type Line = Box<dyn FnMut(&[u8]) -> bool + Send>;

pub struct Out {
    line: Line,
    sent: Sent,
    held: BTreeSet<[u8; 2]>,
    waiting: Arc<AtomicUsize>,
}

impl Out {
    pub fn new(line: Line) -> Self {
        Self {
            line,
            sent: Sent::default(),
            held: BTreeSet::new(),
            waiting: Arc::default(),
        }
    }

    pub fn say(&mut self, messages: &[Vec<u8>]) -> bool {
        for message in messages {
            if !(self.line)(message) {
                continue;
            }
            let [status, first, value] = message[..] else {
                continue;
            };
            let release = match status >> 4 {
                NOTE => status - 16,
                OFF => status,
                TURN if first == PEDAL => status,
                _ => continue,
            };
            if status >> 4 != OFF && value > 0 {
                self.held.insert([release, first]);
            } else {
                self.held.remove(&[release, first]);
            }
        }
        let keeps_up = self.waiting.load(Relaxed) <= MOST;
        if !keeps_up {
            self.rest();
        }
        keeps_up
    }

    pub fn rest(&mut self) {
        for [status, first] in std::mem::take(&mut self.held) {
            (self.line)(&[status, first, 0]);
        }
    }

    pub fn show<'a>(&mut self, wanted: impl Iterator<Item = (&'a str, &'a Value)>) -> Vec<String> {
        let mut messages = self.sent.next(wanted);
        messages.retain(|message| (self.line)(message));
        messages.iter().map(|message| part_of(message)).collect()
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        self.rest();
        self.show(std::iter::empty());
        let end = Instant::now() + LAST;
        while self.waiting.load(Relaxed) > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

pub fn serve(shared: Arc<Shared>) {
    let set = |name: &str, open| shared.state().set(&format!("{IN}{name}"), open);
    let connect = |name: &str, port: &_| {
        let line = connect(&shared, name, port)?;
        set(name, Some(json!(true)));
        Some(line)
    };
    let close = |name: &str| {
        set(name, None);
        shared.release(Some((Kind::Midi, name)));
    };
    attend(&shared, Kind::Midi, listener, ports, connect, close);
}

pub fn serve_out(shared: Arc<Shared>) {
    let start = || MidiOutput::new(OURS).ok();
    let connect = |name: &str, port: &MidiOutputPort| {
        let mut line = start()?.connect(port, "Notes and controls").ok()?;
        let (send, queue) = mpsc::channel::<Vec<u8>>();
        let mut out = Out::new(Box::new(|_| true));
        let (heap, left) = (out.waiting.clone(), out.waiting.clone());
        out.line = Box::new(move |message| {
            heap.fetch_add(message.len(), Relaxed);
            send.send(message.to_vec()).is_ok()
        });
        let (around, device) = (shared.clone(), name.to_owned());
        let play = move || {
            let mut fell = false;
            for message in queue {
                let _ = line.send(&message);
                fell |= left.load(Relaxed) > MOST;
                if left.fetch_sub(message.len(), Relaxed) == message.len() && fell {
                    fell = false;
                    around.trouble(Kind::MidiOut, &device, None);
                }
            }
        };
        let thread = std::thread::Builder::new().name("gemma-midi".into());
        thread.spawn(play).ok()?;
        shared.state().join(name, out);
        Some(())
    };
    let close = |name: &str| {
        let out = shared.state().outs.remove(name);
        drop(out);
    };
    attend(&shared, Kind::MidiOut, start, ports_out, connect, close);
}

fn attend<S, P, C>(
    shared: &Shared,
    kind: Kind,
    start: impl Fn() -> Option<S>,
    ports: impl Fn(&S) -> BTreeMap<String, P>,
    connect: impl Fn(&str, &P) -> Option<C>,
    close: impl Fn(&str),
) {
    let mut scout = None;
    let mut open: BTreeMap<String, C> = BTreeMap::new();
    let trouble = |name: &str, words| shared.trouble(kind, name, words);
    while let Some(need) = shared.needed(kind, scout.is_some(), LOOK) {
        if need.nothing() {
            for (name, _) in std::mem::take(&mut open) {
                close(&name);
            }
            scout = None;
            continue;
        }
        if scout.is_none() {
            scout = start();
        }
        let found = scout.as_ref().map(&ports).unwrap_or_default();
        open.retain(|name, _| {
            let stays = need.is(name) && found.contains_key(name);
            if !stays {
                close(name);
            }
            stays
        });
        for (name, port) in &found {
            if need.is(name) && !open.contains_key(name) {
                let connection = connect(name, port);
                trouble(name, connection.is_none().then(|| taken(name)));
                if let Some(connection) = connection {
                    open.insert(name.clone(), connection);
                }
            }
        }
        for name in &need.devices {
            if !found.contains_key(name) {
                trouble(name, absent(name));
            }
        }
        if scout.is_none() {
            std::thread::sleep(LOOK);
        }
    }
}
