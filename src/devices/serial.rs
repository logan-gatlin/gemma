use super::{Kind, Shared, State, absent, part_and_device, taken, towards, unlike};
use serde_json::{Value, json};
use serialport::{ErrorKind, SerialPort, SerialPortType, available_ports};
use std::{
    collections::BTreeMap,
    fs::read_to_string,
    io::{ErrorKind as Fault, Read, Write},
    sync::Arc,
    time::{Duration, Instant},
};

pub const LINE: &str = "Line at ";
const LOOK: Duration = Duration::from_secs(1);
const TURN: Duration = Duration::from_millis(4);
const WAIT: Duration = Duration::from_millis(1);
const TALKING: Duration = Duration::from_millis(100);
const STARTED: Duration = Duration::from_secs(2);
const LONGEST: usize = 65_536;

pub fn names() -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for port in available_ports().unwrap_or_default() {
        let path = port.port_name;
        let short = path.trim_start_matches("/dev/").to_owned();
        let model = read_to_string(format!("/sys/class/tty/{short}/type"));
        if path.starts_with("/dev/tty.") || model.is_ok_and(|model| model.trim() == "0") {
            continue;
        }
        let name = match port.port_type {
            SerialPortType::UsbPort(usb) => usb.product.map(|name| name.replace('_', " ")),
            _ => None,
        };
        let name = name.unwrap_or(short);
        found.insert(unlike(name, |name| found.contains_key(name)), path);
    }
    found
}

pub fn wanted(state: &State) -> BTreeMap<String, u32> {
    let watched = state.watched.iter().filter(|_| state.playing);
    let watched = watched.filter_map(|control| {
        let (part, device) = part_and_device(control);
        Some((part, device?))
    });
    let driven = state.goals().map(|(part, goal, _)| (part, goal));
    let lines = watched.chain(driven).filter_map(|(part, device)| {
        let speed = part.strip_prefix(LINE)?.parse().ok()?;
        Some((device.to_owned(), speed))
    });
    lines.collect()
}

pub fn read(line: &[u8]) -> Option<Value> {
    let line = String::from_utf8_lossy(line);
    let line = line.trim();
    let parts = line.split([',', ';', ' ', '\t']).filter(|s| !s.is_empty());
    let numbers = parts.map(|part| part.parse::<f64>().ok().filter(|n| n.is_finite()));
    match numbers.collect::<Option<Vec<_>>>() {
        Some(numbers) if numbers.is_empty() => None,
        Some(numbers) if numbers.len() == 1 => Some(json!(numbers[0])),
        Some(numbers) => Some(json!(numbers)),
        None => Some(json!(line)),
    }
}

struct Line {
    port: Box<dyn SerialPort>,
    speed: u32,
    opened: Instant,
    fresh: bool,
    again: bool,
    heard: Vec<u8>,
    saying: Vec<u8>,
    said: Option<Value>,
}

impl Line {
    fn new(port: Box<dyn SerialPort>, speed: u32) -> Self {
        Self {
            port,
            speed,
            opened: Instant::now(),
            fresh: true,
            again: true,
            heard: Vec::new(),
            saying: Vec::new(),
            said: None,
        }
    }

    fn hear(&mut self) -> std::io::Result<Vec<Value>> {
        let mut bytes = [0; 4096];
        let size = match self.port.read(&mut bytes) {
            Ok(0) => return Err(Fault::UnexpectedEof.into()),
            Ok(size) => size,
            Err(error) if matches!(error.kind(), Fault::TimedOut | Fault::Interrupted) => 0,
            Err(error) => return Err(error),
        };
        self.heard.extend(&bytes[..size]);
        let mut lines: Vec<_> = self.heard.split(|byte| *byte == b'\n').collect();
        let rest = lines.pop().unwrap_or_default().to_vec();
        let cut = usize::from(self.fresh && self.opened.elapsed() < TALKING);
        let found: Vec<_> = lines
            .iter()
            .skip(cut)
            .filter_map(|line| read(line))
            .collect();
        self.fresh &= lines.is_empty();
        self.heard = if rest.len() < LONGEST {
            rest
        } else {
            Vec::new()
        };
        Ok(found)
    }

    fn say(&mut self, value: Option<Value>) -> std::io::Result<bool> {
        if self.again && self.opened.elapsed() > STARTED {
            self.again = false;
            self.said = None;
        }
        let new = self.saying.is_empty() && value.is_some() && value != self.said;
        if new {
            let words = value.as_ref().and_then(Value::as_str);
            self.saying = format!("{}\n", words.unwrap_or_default()).into_bytes();
            self.said = value;
        }
        if self.saying.is_empty() {
            return Ok(false);
        }
        match self.port.write(&self.saying) {
            Ok(size) => drop(self.saying.drain(..size)),
            Err(error) if matches!(error.kind(), Fault::TimedOut | Fault::Interrupted) => {}
            Err(error) => return Err(error),
        }
        Ok(new)
    }
}

fn open(name: &str, path: Option<&String>, speed: u32) -> Result<Line, String> {
    let lost = || absent(name).unwrap_or_default();
    let port = serialport::new(path.ok_or_else(lost)?, speed).timeout(WAIT);
    match port.open() {
        Ok(port) => Ok(Line::new(port, speed)),
        Err(error) => Err(match error.kind {
            ErrorKind::NoDevice => lost(),
            ErrorKind::Io(Fault::PermissionDenied) => {
                format!("You do not have permission to use {name}.")
            }
            _ => taken(name),
        }),
    }
}

pub fn serve(shared: Arc<Shared>) {
    let mut lines: BTreeMap<String, Line> = BTreeMap::new();
    let mut looked: Option<Instant> = None;
    let trouble = |name: &str, words: Option<String>| {
        shared.trouble(name, words.clone());
        shared.trouble(&towards(name), words);
    };
    let mut busy = false;
    while let Some(need) = shared.needed(Kind::Serial, busy, TURN) {
        busy = !need.nothing();
        let (wanted, mut words) = {
            let state = shared.state();
            let goals = state.goals().filter(|(part, ..)| part.starts_with(LINE));
            let words = goals.map(|(_, goal, value)| (goal.to_owned(), value.clone()));
            (wanted(&state), words.collect::<BTreeMap<_, _>>())
        };
        lines.retain(|name, line| wanted.get(name) == Some(&line.speed));
        let missing = wanted.iter().filter(|(name, _)| !lines.contains_key(*name));
        let missing: Vec<_> = missing.collect();
        if missing.is_empty() {
            looked = None;
        } else if looked.is_none_or(|looked| looked.elapsed() > LOOK) {
            looked = Some(Instant::now());
            let found = names();
            for (name, speed) in missing {
                let path = found.get(name).or(name.starts_with('/').then_some(name));
                match open(name, path, *speed) {
                    Ok(line) => {
                        lines.insert(name.clone(), line);
                        trouble(name, None);
                    }
                    Err(words) => trouble(name, Some(words)),
                }
            }
        }
        lines.retain(|name, line| {
            let part = format!("{LINE}{}", line.speed);
            let said = line.say(words.remove(name));
            if matches!(said, Ok(true)) {
                shared.state().sent(format!("{part} to {name}"));
            }
            match said.and_then(|_| line.hear()) {
                Ok(values) => {
                    for value in values {
                        shared.touch(name, &part, value);
                    }
                    true
                }
                Err(_) => {
                    trouble(name, absent(name));
                    false
                }
            }
        });
    }
}
