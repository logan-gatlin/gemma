use super::helper;
use crate::windows::{Monitor, Wanted, Word};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::PathBuf,
    process::{ChildStdin, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    thread,
    time::{Duration, Instant},
};

const SOON: Duration = Duration::from_secs(5);

type Wake = Box<dyn Fn() + Send>;
type Point = Box<dyn Fn(Value) + Send>;

#[derive(Clone, Copy, Serialize)]
struct Size {
    width: u32,
    height: u32,
}

struct Open {
    monitor: String,
    size: Option<Size>,
    file: Option<PathBuf>,
    asks_anew: bool,
}

impl Open {
    fn on(monitor: String) -> Self {
        Self {
            monitor,
            size: None,
            file: None,
            asks_anew: true,
        }
    }
}

struct Show {
    nodes: BTreeMap<String, String>,
    end: Box<dyn FnOnce(Result<(), String>) + Send>,
}

struct Helper {
    orders: ChildStdin,
    started: Instant,
}

#[derive(Default)]
struct State {
    real: bool,
    helper: Option<Helper>,
    monitors: Vec<Monitor>,
    open: BTreeMap<String, Open>,
    asleep: BTreeMap<String, String>,
    wake: Option<Wake>,
    point: Option<Point>,
    show: Option<Show>,
}

#[derive(Clone, Default)]
pub struct Windows(Arc<Mutex<State>>);

impl State {
    fn cast(&mut self, show: &BTreeMap<String, String>) {
        let mut free: Vec<_> = self.monitors.iter().map(|m| &m.id).collect();
        let mut places = BTreeMap::new();
        for (node, monitor) in show {
            if let Some(at) = free.iter().position(|id| *id == monitor) {
                places.insert(node, free.remove(at));
            }
        }
        for node in show.keys() {
            if !free.is_empty() && !places.contains_key(node) {
                places.insert(node, free.remove(0));
            }
        }
        let open = std::mem::take(&mut self.open).into_values();
        let mut open: BTreeMap<_, _> = open.map(|o| (o.monitor.clone(), o)).collect();
        let places = places.into_iter().map(|(node, monitor)| {
            let open = open.remove(monitor);
            let open = open.unwrap_or_else(|| Open::on(monitor.clone()));
            (node.clone(), open)
        });
        self.open = places.collect();
        self.send();
    }

    fn end(&mut self, result: Result<(), String>) {
        if let Some(show) = self.show.take() {
            (show.end)(result);
        }
    }

    fn close(&mut self, monitor: &str) {
        let open = &self.open;
        let shows = |node: &String| open.get(node).is_some_and(|open| open.monitor == monitor);
        if let Some(show) = &mut self.show {
            show.nodes.retain(|node, _| !shows(node));
            if show.nodes.is_empty() {
                self.end(Ok(()));
            }
        }
        self.open.retain(|_, open| open.monitor != monitor);
    }

    fn arrange(&mut self, now: Vec<Monitor>) {
        let lost = std::mem::replace(&mut self.monitors, now);
        if let Some(show) = &self.show {
            return self.cast(&show.nodes.clone());
        }
        for mut monitor in lost {
            let used = self.open.values().any(|open| open.monitor == monitor.id);
            if !used || self.monitors.iter().any(|m| m.id == monitor.id) {
                continue;
            }
            if self.monitors.iter().any(|m| m.overlaps(&monitor)) {
                let ends = self.monitors.iter().map(|m| m.place[0] + m.place[2]);
                monitor.place[0] = ends.fold(f64::MIN, f64::max);
            }
            monitor.gone = true;
            self.monitors.push(monitor);
        }
        for open in self.open.values_mut() {
            if self.monitors.iter().any(|m| m.gone && m.id == open.monitor) {
                *open = Open::on(std::mem::take(&mut open.monitor));
            }
        }
    }

    fn on(&mut self, monitor: &str) -> Option<&mut Open> {
        let mut open = self.open.values_mut();
        open.find(|open| open.monitor == monitor)
    }

    fn hear(&mut self, word: Word) {
        match word {
            Word::Monitors(monitors) => self.arrange(monitors),
            Word::Sized {
                monitor,
                width,
                height,
            } => {
                if let Some(open) = self.on(&monitor) {
                    open.size = Some(Size { width, height });
                    open.asks_anew = true;
                }
            }
            Word::Missed(monitor) => {
                if let Some(open) = self.on(&monitor) {
                    open.asks_anew = true;
                }
            }
            Word::Pointed { at, size, pressed } => {
                if let Some(point) = &self.point {
                    point(json!([at[0], at[1], pressed, size[0], size[1]]));
                }
                return;
            }
            Word::Closed(monitor) => self.close(&monitor),
            Word::Escaped(monitor) => {
                self.close(&monitor);
                self.end(Ok(()));
            }
        }
        self.told();
    }

    fn is_served_since(&self, started: Instant) -> bool {
        self.helper.as_ref().is_some_and(|h| h.started == started)
    }

    fn told(&self) {
        if let Some(wake) = &self.wake {
            wake();
        }
    }

    fn send(&mut self) {
        let open = self.open.values_mut();
        let wanted: Wanted = open
            .map(|open| (open.monitor.clone(), open.file.take()))
            .collect();
        if let Some(Helper { orders, .. }) = &mut self.helper {
            let _ = writeln!(orders, "{}", json!(wanted));
        }
        let open = &self.open;
        self.monitors
            .retain(|m| !m.gone || open.values().any(|open| open.monitor == m.id));
        self.told();
    }
}

impl Windows {
    pub fn new(real: bool) -> Self {
        Self(Arc::new(Mutex::new(State {
            real,
            ..State::default()
        })))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn on_news(&self, wake: impl Fn() + Send + 'static) {
        self.state().wake = Some(Box::new(wake));
    }

    pub fn on_pointer(&self, point: impl Fn(Value) + Send + 'static) {
        self.state().point = Some(Box::new(point));
    }

    pub fn press(&self, node: &str, monitor: &str) {
        let mut state = self.state();
        let before = state.open.remove(node);
        if before.is_none_or(|open| open.monitor != monitor) {
            let mut taken = state.open.extract_if(.., |_, open| open.monitor == monitor);
            let taken = taken.next().map(|(_, open)| open);
            let open = taken.unwrap_or_else(|| Open::on(monitor.to_owned()));
            state.open.insert(node.to_owned(), open);
        }
        state.send();
    }

    pub fn pose(&self, node: &str, monitors: Vec<Monitor>, open: Option<String>) {
        let mut state = self.state();
        state.monitors = monitors;
        let open = open.map(|monitor| (node.to_owned(), Open::on(monitor)));
        state.open = open.into_iter().collect();
        state.told();
    }

    pub fn close(&self) {
        let mut state = self.state();
        if !std::mem::take(&mut state.open).is_empty() {
            state.send();
        }
    }

    pub fn sleep(&self) {
        let mut state = self.state();
        let open = std::mem::take(&mut state.open);
        if !open.is_empty() {
            state.asleep = open.into_iter().map(|(id, o)| (id, o.monitor)).collect();
            state.send();
        }
    }

    pub fn wake(&self) {
        let mut state = self.state();
        let open = std::mem::take(&mut state.asleep);
        if !open.is_empty() {
            let open = open
                .into_iter()
                .map(|(id, monitor)| (id, Open::on(monitor)));
            state.open.extend(open);
            state.send();
        }
    }

    pub fn show(
        &self,
        nodes: BTreeMap<String, String>,
        end: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let end = Box::new(end);
        self.state().show = Some(Show { nodes, end });
    }

    pub fn tend(&self, nodes: &BTreeMap<&str, &str>) {
        let mut state = self.state();
        let before = state.open.len();
        state
            .open
            .retain(|node, _| nodes.contains_key(node.as_str()));
        if state.open.len() != before {
            state.send();
        }
        if nodes.is_empty() {
            state.helper = None;
            state.monitors.clear();
        } else if state.real && state.helper.is_none() {
            self.start(&mut state);
        }
    }

    fn start(&self, state: &mut State) {
        match serve(Arc::downgrade(&self.0)) {
            Ok(helper) => {
                state.helper = Some(helper);
                state.send();
            }
            Err(error) => eprintln!("Gemma could not look for monitors: {error}"),
        }
    }

    fn lost(&self, started: Instant) {
        let mut state = self.state();
        if !state.is_served_since(started) {
            return;
        }
        state.helper = None;
        state.monitors.clear();
        for open in state.open.values_mut() {
            *open = Open::on(std::mem::take(&mut open.monitor));
        }
        if started.elapsed() > SOON {
            self.start(&mut state);
        } else {
            state.open.clear();
            state.end(Err("The windows could not be opened.".into()));
        }
        state.told();
    }

    pub fn shown(&self) -> Value {
        let state = self.state();
        let open = state.open.iter();
        let open: BTreeMap<_, _> = open.map(|(node, open)| (node, &open.monitor)).collect();
        json!({ "monitors": state.monitors, "open": open })
    }

    pub fn wants(&self) -> Value {
        let state = self.state();
        let open = state.open.iter().filter(|(_, open)| !open.asks_anew);
        let sizes: BTreeMap<_, _> = open
            .filter_map(|(node, open)| Some((node, open.size?)))
            .collect();
        json!(sizes)
    }

    pub fn left_out(&self) -> bool {
        let state = self.state();
        let mut open = state.open.values();
        open.any(|open| open.asks_anew && open.size.is_some())
    }

    pub fn give(&self, wanted: &Value, files: BTreeMap<String, PathBuf>) {
        let mut state = self.state();
        for (node, open) in &mut state.open {
            open.asks_anew &= wanted.get(node).is_some();
        }
        if files.is_empty() {
            return;
        }
        for (node, file) in files {
            if let Some(open) = state.open.get_mut(&node) {
                open.file = Some(file);
            } else {
                let _ = fs::remove_file(file);
            }
        }
        state.send();
    }
}

fn serve(windows: Weak<Mutex<State>>) -> io::Result<Helper> {
    let (mut child, words) = helper::start::<Word>(&["windows"], Stdio::piped())?;
    let orders = child.stdin.take();
    let orders = orders.ok_or_else(|| io::Error::other("no pipe"))?;
    let started = Instant::now();
    thread::Builder::new()
        .name("gemma-windows".into())
        .spawn(move || {
            for word in words.map_while(Result::ok) {
                let Some(windows) = windows.upgrade().map(Windows) else {
                    break;
                };
                let mut state = windows.state();
                if !state.is_served_since(started) {
                    break;
                }
                state.hear(word);
            }
            let _ = child.kill();
            let _ = child.wait();
            if let Some(windows) = windows.upgrade().map(Windows) {
                windows.lost(started);
            }
        })?;
    Ok(Helper { orders, started })
}

#[test]
fn a_node_has_one_window_and_a_monitor_one_node() {
    let windows = Windows::default();
    let monitors = |ids: &[&str]| {
        let monitors = ids.iter().enumerate().map(|(i, id)| Monitor {
            id: (*id).into(),
            name: (*id).into(),
            place: [100. * i as f64, 0., 100., 50.],
            width: 100,
            height: 50,
            gone: false,
        });
        Word::Monitors(monitors.collect())
    };
    let open = || windows.shown()["open"].clone();
    windows.state().hear(monitors(&["left", "right"]));
    windows.tend(&BTreeMap::from([("a", ""), ("b", "")]));
    windows.press("a", "left");
    windows.press("a", "right");
    assert_eq!(open(), json!({"a": "right"}));
    assert_eq!(windows.wants(), json!({}));
    windows.state().hear(Word::Sized {
        monitor: "right".into(),
        width: 100,
        height: 50,
    });
    assert_eq!(windows.wants(), json!({}));
    windows.give(&json!({}), BTreeMap::new());
    assert_eq!(windows.wants(), json!({"a": {"width": 100, "height": 50}}));
    windows.press("b", "right");
    assert_eq!(open(), json!({"b": "right"}));
    assert_eq!(windows.wants(), json!({"b": {"width": 100, "height": 50}}));

    windows.state().hear(monitors(&["left"]));
    let gone = &windows.shown()["monitors"][1];
    assert_eq!(
        (&gone["id"], &gone["gone"]),
        (&json!("right"), &json!(true))
    );
    assert_eq!(windows.wants(), json!({}));
    windows.press("b", "right");
    assert_eq!(windows.shown()["monitors"].as_array().unwrap().len(), 1);

    windows.press("a", "left");
    windows.tend(&BTreeMap::from([("b", "")]));
    windows.tend(&BTreeMap::from([("a", ""), ("b", "")]));
    assert_eq!(open(), json!({}));
    windows.press("a", "left");
    windows.state().hear(Word::Closed("left".into()));
    assert_eq!(open(), json!({}));

    let places = |ids: &[&str]| {
        windows.state().hear(monitors(ids));
        open()
    };
    let (told, ended) = std::sync::mpsc::channel();
    let nodes = [("a", "gone"), ("b", "left"), ("c", "right")];
    let nodes = nodes.map(|(node, monitor)| (node.to_owned(), monitor.to_owned()));
    windows.show(nodes.into(), move |end| told.send(end).unwrap());
    assert_eq!(places(&["left"]), json!({"b": "left"}));
    assert_eq!(places(&["right"]), json!({"c": "right"}));
    assert_eq!(places(&["new", "left"]), json!({"a": "new", "b": "left"}));
    windows.state().hear(Word::Closed("new".into()));
    assert_eq!(places(&["new", "left"]), json!({"b": "left", "c": "new"}));
    windows.state().hear(Word::Closed("new".into()));
    assert!(ended.try_recv().is_err());
    windows.state().hear(Word::Escaped("left".into()));
    assert_eq!(ended.try_recv(), Ok(Ok(())));
}
