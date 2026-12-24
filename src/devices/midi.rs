use super::{Shared, absent, unlike};
use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

pub const KNOB: &str = "Knob ";
pub const WHEEL: &str = "Modulation wheel";
const LOOK: Duration = Duration::from_secs(1);
const NOTES: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];

pub fn read(message: &[u8]) -> Option<(String, f64)> {
    let (&status, data) = message.split_first()?;
    let channel = (status & 15) + 1;
    let (part, value) = match (status >> 4, data) {
        (8, [note, ..]) => (name(*note), 0.),
        (9, [note, velocity, ..]) => (name(*note), f64::from(u8::from(*velocity > 0))),
        (11, [1, value, ..]) => (WHEEL.into(), f64::from(*value) / 127.),
        (11, [64, value, ..]) => ("Sustain pedal".into(), f64::from(*value) / 127.),
        (11, [120..=127, ..]) => return None,
        (11, [knob, value, ..]) => (format!("{KNOB}{knob}"), f64::from(*value) / 127.),
        (13, [value, ..]) => ("Key pressure".into(), f64::from(*value) / 127.),
        (14, [low, high, ..]) => {
            let bend = f64::from(u16::from(*high) << 7 | u16::from(*low)) - 8192.;
            let reach = if bend > 0. { 8191. } else { 8192. };
            ("Pitch bend".into(), bend / reach)
        }
        _ => return None,
    };
    let part = match channel {
        1 => part,
        _ => format!("{part} (channel {channel})"),
    };
    Some((part, value))
}

fn name(note: u8) -> String {
    let octave = i32::from(note / 12) - 1;
    format!("Note {}{octave}", NOTES[usize::from(note % 12)])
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
    let listen = move |_, message: &[u8], _: &mut ()| {
        if let Some((part, value)) = read(message) {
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
    while let Some(need) = shared.needed(false, scout.is_some(), LOOK) {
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
