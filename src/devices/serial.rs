use super::{Kind, LOOK, Shared, State, absent, line, slow, taken, unlike};
use serde_json::json;
use serialport::{ErrorKind, SerialPort, SerialPortType, available_ports};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::read_to_string,
    io::{ErrorKind as Fault, Read, Write},
    sync::Arc,
    time::{Duration, Instant},
};

const WIRE: &str = "serial:";
const TURN: Duration = Duration::from_millis(4);
const WAIT: Duration = Duration::from_millis(1);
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
    let wires = state.watched.iter().filter(|_| state.playing);
    let wires = wires.filter_map(|control| {
        let (_, wired) = control.split_once(WIRE)?;
        let (name, speed) = wire(wired).filter(|_| line(control).is_some())?;
        Some((name.to_owned(), speed))
    });
    let mut wanted = BTreeMap::<_, BTreeSet<_>>::new();
    for (name, speed) in wires {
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

struct Line {
    port: Box<dyn SerialPort>,
    speed: u32,
    saying: Vec<u8>,
    full: bool,
}

impl Line {
    fn new(port: Box<dyn SerialPort>, speed: u32) -> Self {
        Self {
            port,
            speed,
            saying: Vec::new(),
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

    fn say(&mut self) -> std::io::Result<bool> {
        if self.saying.is_empty() {
            return Ok(false);
        }
        match self.port.write(&self.saying) {
            Ok(size) => {
                self.saying.drain(..size);
                Ok(size > 0)
            }
            Err(error) if matches!(error.kind(), Fault::TimedOut | Fault::Interrupted) => Ok(false),
            Err(error) => Err(error),
        }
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
    let open =
        |name: &str, line: &Line, value| shared.state().set(&address(name, line.speed), value);
    let close = |name: &str, line: &Line| open(name, line, None);
    for need in shared.requests(Kind::Serial, TURN) {
        let wanted = wanted(&shared.state());
        let valid =
            |name: &str, line: &Line| wanted.get(name) == Some(&BTreeSet::from([line.speed]));
        let missing = need.missing(&mut lines, valid, close);
        if missing.is_empty() {
            looked = None;
        } else if looked.is_none_or(|looked| looked.elapsed() > LOOK) {
            looked = Some(Instant::now());
            let found = names();
            for name in missing {
                let Some(speeds) = wanted.get(&name) else {
                    continue;
                };
                let path = found.get(&name).or(name.starts_with('/').then_some(&name));
                let line = connect(&name, path, speeds);
                if let Some(line) = shared.opened(Kind::Serial, &name, line) {
                    open(&name, &line, Some(json!(true)));
                    lines.insert(name, line);
                }
            }
        }
        lines.retain(|name, line| {
            let more = shared.state().waiting(&address(name, line.speed));
            line.saying.extend(more.into_iter().flatten());
            line.full = line.saying.len() > LONGEST || line.full && !line.saying.is_empty();
            let full = slow(name).filter(|_| line.full);
            shared.trouble(Kind::SerialOut, name, full);
            let said = line.say();
            if matches!(said, Ok(true)) {
                shared
                    .state()
                    .sent(format!("Line at {} to {name}", line.speed));
            }
            match said.and_then(|_| line.hear()) {
                Ok(bytes) => {
                    if !bytes.is_empty() {
                        let mut state = shared.state();
                        state.came(&address(name, line.speed), &bytes);
                    }
                    true
                }
                Err(_) => {
                    close(name, line);
                    shared.trouble(Kind::Serial, name, absent(name));
                    false
                }
            }
        });
    }
}
