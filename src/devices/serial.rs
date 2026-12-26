use super::{Kind, Shared, State, absent, line, part_and_device, slow, taken, unlike};
use serde_json::{Value, json};
use serialport::{ErrorKind, SerialPort, SerialPortType, available_ports};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::read_to_string,
    io::{ErrorKind as Fault, Read, Write},
    sync::Arc,
    time::{Duration, Instant},
};

pub const LINE: &str = "Line at ";
const WIRE: &str = "serial:";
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

pub fn wanted(state: &State) -> BTreeMap<String, BTreeSet<u32>> {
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
    let wires = state.watched.iter().filter(|_| state.playing);
    let wires = wires.filter_map(|control| {
        let (_, wired) = control.split_once(WIRE)?;
        let (name, speed) = wire(wired).filter(|_| line(control).is_some())?;
        Some((name.to_owned(), speed))
    });
    let mut wanted = BTreeMap::<_, BTreeSet<_>>::new();
    for (name, speed) in lines.chain(wires) {
        wanted.entry(name).or_default().insert(speed);
    }
    wanted
}

pub fn wire(wired: &str) -> Option<(&str, u32)> {
    let (name, speed) = wired.rsplit_once('?')?;
    Some((name, speed.parse().ok()?))
}

fn address(name: &str, speed: u32) -> String {
    format!("{WIRE}{name}?{speed}")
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
    full: bool,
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
            full: false,
        }
    }

    fn hear(&mut self) -> std::io::Result<Vec<u8>> {
        let mut bytes = [0; 4096];
        let size = match self.port.read(&mut bytes) {
            Ok(0) => return Err(Fault::UnexpectedEof.into()),
            Ok(size) => size,
            Err(error) if matches!(error.kind(), Fault::TimedOut | Fault::Interrupted) => 0,
            Err(error) => return Err(error),
        };
        Ok(bytes[..size].to_vec())
    }

    fn values(&mut self, bytes: &[u8]) -> Vec<Value> {
        self.heard.extend(bytes);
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
        found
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

fn connect(name: &str, path: Option<&String>, speeds: &BTreeSet<u32>) -> Result<Line, String> {
    let speed = *speeds.first().unwrap_or(&0);
    if let Some(other) = speeds.iter().nth(1) {
        return Err(format!(
            "{name} runs at one speed, not at {speed} and {other}."
        ));
    }
    let lost = || absent(name).unwrap_or_default();
    let port = serialport::new(path.ok_or_else(lost)?, speed).timeout(WAIT);
    match port.open() {
        Ok(port) => Ok(Line::new(port, speed)),
        Err(error) => Err(match error.kind {
            ErrorKind::NoDevice => lost(),
            ErrorKind::InvalidInput => format!("{name} doesn't run at {speed}."),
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
        shared.trouble(Kind::Serial, name, words.clone());
        shared.trouble(Kind::SerialOut, name, words);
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
        let open = |name: &str, speed, open: bool| {
            let open = open.then(|| json!(true));
            shared.state().set(&address(name, speed), open);
        };
        lines.retain(|name, line| {
            let stays = wanted.get(name) == Some(&BTreeSet::from([line.speed]));
            if !stays {
                open(name, line.speed, false);
            }
            stays
        });
        let missing = wanted.iter().filter(|(name, _)| !lines.contains_key(*name));
        let missing: Vec<_> = missing.collect();
        if missing.is_empty() {
            looked = None;
        } else if looked.is_none_or(|looked| looked.elapsed() > LOOK) {
            looked = Some(Instant::now());
            let found = names();
            for (name, speeds) in missing {
                let path = found.get(name).or(name.starts_with('/').then_some(name));
                match connect(name, path, speeds) {
                    Ok(line) => {
                        open(name, line.speed, true);
                        lines.insert(name.clone(), line);
                        trouble(name, None);
                    }
                    Err(words) => trouble(name, Some(words)),
                }
            }
        }
        lines.retain(|name, line| {
            let part = format!("{LINE}{}", line.speed);
            let more = shared.state().waiting(&address(name, line.speed));
            line.saying.extend(more.into_iter().flatten());
            line.full = line.saying.len() > LONGEST || line.full && !line.saying.is_empty();
            let full = slow(name).filter(|_| line.full);
            shared.trouble(Kind::SerialOut, name, full);
            let said = line.say(words.remove(name));
            if matches!(said, Ok(true)) {
                shared.state().sent(format!("{part} to {name}"));
            }
            match said.and_then(|_| line.hear()) {
                Ok(bytes) => {
                    if !bytes.is_empty() {
                        let mut state = shared.state();
                        state.came(&address(name, line.speed), &bytes);
                    }
                    for value in line.values(&bytes) {
                        shared.touch(name, &part, value);
                    }
                    true
                }
                Err(_) => {
                    open(name, line.speed, false);
                    trouble(name, absent(name));
                    false
                }
            }
        });
    }
}
