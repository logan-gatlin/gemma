use super::{Kind, Shared, absent, unlike};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

pub const KNOB: &str = "Knob ";
pub const NOTES: &str = "Notes";
pub const WHEEL: &str = "Modulation wheel";
const LOOK: Duration = Duration::from_secs(1);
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
                    parts.push((format!("Endless knob {knob}"), by));
                }
                parts
            }
            (13, [value, ..]) => vec![("Key pressure".into(), whole(*value))],
            (14, [low, high, ..]) => {
                let bend = f64::from(u16::from(*high) << 7 | u16::from(*low)) - 8192.;
                let reach = if bend > 0. { 8191. } else { 8192. };
                vec![("Pitch bend".into(), json!(bend / reach))]
            }
            _ => Vec::new(),
        };
        if channel > 1 {
            for (part, _) in &mut parts {
                part.push_str(&format!(" (channel {channel})"));
            }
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

fn ports(input: &MidiInput) -> BTreeMap<String, MidiInputPort> {
    let mut found = BTreeMap::new();
    for port in input.ports() {
        if let Ok(name) = input.port_name(&port) {
            let name = unlike(plain(&name).to_owned(), |name| found.contains_key(name));
            found.insert(name, port);
        }
    }
    found
}

fn listener() -> Result<MidiInput, midir::InitError> {
    let mut input = MidiInput::new("Gemma")?;
    input.ignore(Ignore::All);
    Ok(input)
}

fn connect(
    shared: &Arc<Shared>,
    name: &str,
    port: &MidiInputPort,
) -> Result<MidiInputConnection<()>, String> {
    let (shared, device) = (shared.clone(), name.to_owned());
    let mut keys = Keys::default();
    let listen = move |_, message: &[u8], _: &mut ()| {
        for (part, value) in keys.read(message) {
            shared.touch(&device, &part, value);
        }
    };
    let input = listener().map_err(|error| error.to_string())?;
    let connection = input.connect(port, "Controls", listen, ());
    connection.map_err(|error| error.to_string())
}

pub fn serve(shared: Arc<Shared>) {
    let mut scout = None;
    let mut open: BTreeMap<String, MidiInputConnection<()>> = BTreeMap::new();
    while let Some(need) = shared.needed(Kind::Midi, scout.is_some(), LOOK) {
        if need.nothing() {
            for (name, _) in std::mem::take(&mut open) {
                shared.release(Some(&name));
            }
            scout = None;
            continue;
        }
        if scout.is_none() {
            scout = listener().ok();
        }
        let found = scout.as_ref().map(ports).unwrap_or_default();
        open.retain(|name, _| {
            let stays = need.is(name) && found.contains_key(name);
            if !stays {
                shared.release(Some(name));
            }
            stays
        });
        for (name, port) in &found {
            if need.is(name) && !open.contains_key(name) {
                match connect(&shared, name, port) {
                    Ok(connection) => {
                        open.insert(name.clone(), connection);
                        shared.trouble(name, None);
                    }
                    Err(_) => shared.trouble(
                        name,
                        Some(format!(
                            "{name} could not be opened. Another program may be using it."
                        )),
                    ),
                }
            }
        }
        for name in need
            .devices
            .iter()
            .filter(|name| !found.contains_key(*name))
        {
            shared.trouble(name, absent(name));
        }
        if scout.is_none() {
            std::thread::sleep(LOOK);
        }
    }
}
