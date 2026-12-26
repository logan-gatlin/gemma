use super::{Kind, Shared, taken, udp::OUT};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::UdpSocket,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

pub const PORT: &str = "port ";
const LOOK: Duration = Duration::from_secs(1);
const TURN: Duration = Duration::from_millis(100);
const DEEP: usize = 8;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn block<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn text(&mut self) -> Option<&'a str> {
        let end = self.0.iter().position(|byte| *byte == 0)?;
        let text = str::from_utf8(self.take(end)?).ok()?;
        self.take((4 - end % 4).min(self.0.len()))?;
        Some(text)
    }

    fn value(&mut self, tag: char) -> Option<Option<Value>> {
        Some(Some(match tag {
            'i' => json!(i32::from_be_bytes(self.block()?)),
            'h' => json!(i64::from_be_bytes(self.block()?)),
            'f' => json!(f32::from_be_bytes(self.block()?)),
            'd' => json!(f64::from_be_bytes(self.block()?)),
            's' | 'S' => json!(self.text()?),
            'T' => json!(true),
            'F' => json!(false),
            'b' => {
                let size = usize::try_from(u32::from_be_bytes(self.block()?)).ok()?;
                self.take(size)?;
                self.take((4 - size % 4) % 4)?;
                return Some(None);
            }
            'c' | 'm' | 'r' => return self.take(4).map(|_| None),
            't' => return self.take(8).map(|_| None),
            _ => return Some(None),
        }))
    }
}

pub fn read(packet: &[u8], deep: usize, tell: &mut impl FnMut(&str, Value)) -> Option<()> {
    let mut reader = Reader(packet);
    let address = reader.text()?;
    if address == "#bundle" {
        reader.take(8)?;
        while deep < DEEP && !reader.0.is_empty() {
            let size = usize::try_from(u32::from_be_bytes(reader.block()?)).ok()?;
            read(reader.take(size)?, deep + 1, tell);
        }
        return Some(());
    }
    if !address.starts_with('/') || address.contains(' ') {
        return None;
    }
    let mut values = Vec::new();
    if !reader.0.is_empty() {
        for tag in reader.text()?.strip_prefix(',')?.chars() {
            values.extend(reader.value(tag)?.filter(|value| !value.is_null()));
        }
    }
    match values.len() {
        0 => {
            tell(address, json!(true));
            tell(address, json!(false));
        }
        1 => tell(address, values.remove(0)),
        _ => tell(address, values.into()),
    }
    Some(())
}

struct Line {
    over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Line {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn address(name: &str) -> String {
    format!("{OUT}{}", name.trim_start_matches(PORT))
}

fn listen(shared: &Arc<Shared>, name: &str) -> Option<Line> {
    let number: u16 = name.strip_prefix(PORT)?.parse().ok()?;
    let socket = UdpSocket::bind(("0.0.0.0", number)).ok()?;
    socket.set_read_timeout(Some(TURN)).ok()?;
    let over = Arc::new(AtomicBool::new(false));
    let (shared, name, done) = (shared.clone(), name.to_owned(), over.clone());
    let line = address(&name);
    let hear = move || {
        let mut packet = vec![0; 65_536];
        while !done.load(Ordering::Relaxed) {
            if let Ok(size) = socket.recv(&mut packet) {
                let mut state = shared.state();
                state.came(&line, &packet[..size]);
                let hears = state.hears(&name, size);
                drop(state);
                if !hears {
                    continue;
                }
                read(&packet[..size], 0, &mut |address, value| {
                    shared.touch(&name, address, value);
                });
            }
        }
    };
    let thread = std::thread::Builder::new().name("gemma-osc".into());
    let thread = Some(thread.spawn(hear).ok()?);
    Some(Line { over, thread })
}

pub fn serve(shared: Arc<Shared>) {
    let mut open: BTreeMap<String, Line> = BTreeMap::new();
    let mut busy = false;
    while let Some(need) = shared.needed(Kind::Osc, busy || !open.is_empty(), LOOK) {
        let set = |name: &str, open: bool| {
            let open = open.then(|| json!(true));
            shared.state().set(&address(name), open);
        };
        open.retain(|name, _| {
            let stays = need.is(name);
            if !stays {
                set(name, false);
            }
            stays
        });
        busy = false;
        for name in &need.devices {
            if open.contains_key(name) {
                continue;
            }
            if let Some(line) = listen(&shared, name) {
                open.insert(name.clone(), line);
                set(name, true);
                shared.trouble(Kind::Osc, name, None);
            } else {
                busy = true;
                shared.trouble(Kind::Osc, name, Some(taken(&format!("P{}", &name[1..]))));
            }
        }
    }
}
