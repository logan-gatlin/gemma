use super::helper;
use crate::windows::{Monitor, Wanted, Word};
use gemma::devices::{News, Watched};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{ChildStdin, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    thread,
    time::{Duration, Instant},
};

const SOON: Duration = Duration::from_secs(5);
const SCREEN: &str = "screen:";

static LEFT: Mutex<BTreeMap<PathBuf, BTreeMap<String, String>>> = Mutex::new(BTreeMap::new());

type Wake = Box<dyn Fn() + Send>;
type Point = Box<dyn Fn([f64; 2], u8, [f64; 2], f64) + Send>;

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
    presented: bool,
}

impl Open {
    fn on(monitor: String) -> Self {
        Self {
            monitor,
            size: None,
            file: None,
            asks_anew: true,
            presented: false,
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
    answer: Option<fn(bool)>,
    monitors: Vec<Monitor>,
    open: BTreeMap<String, Open>,
    returning: BTreeMap<String, String>,
    opening: bool,
    tended: bool,
    listed: bool,
    lit: BTreeMap<String, bool>,
    heard: BTreeMap<String, News>,
    wake: Option<Wake>,
    point: Option<Point>,
    show: Option<Show>,
    staged: Option<BTreeMap<String, String>>,
    held: BTreeSet<String>,
}

#[derive(Clone, Default)]
pub struct Windows(Arc<Mutex<State>>);

impl State {
    fn cast(&mut self) {
        let Some(Show { nodes: show, .. }) = &self.show else {
            return;
        };
        let open = std::mem::take(&mut self.open).into_iter();
        let (kept, open): (BTreeMap<_, _>, BTreeMap<_, _>) =
            open.partition(|(node, _)| self.lit.contains_key(node));
        let free = self.monitors.iter().filter(|m| !m.gone);
        let free = free.filter(|m| !kept.values().any(|open| open.monitor == m.id));
        let mut free: Vec<_> = free.collect();
        let mut places = BTreeMap::new();
        for (node, monitor) in show {
            if let Some(at) = free
                .iter()
                .position(|m| gemma::address::of(SCREEN, &m.name) == *monitor)
            {
                places.insert(node, &free.remove(at).id);
            }
        }
        for node in show.keys() {
            if !free.is_empty() && !places.contains_key(node) {
                places.insert(node, &free.remove(0).id);
            }
        }
        let open = open.into_values();
        let mut open: BTreeMap<_, _> = open.map(|o| (o.monitor.clone(), o)).collect();
        let places = places.into_iter().map(|(node, monitor)| {
            let open = open.remove(monitor);
            let open = open.unwrap_or_else(|| Open::on(monitor.clone()));
            (node.clone(), open)
        });
        self.open = places.chain(kept).collect();
        self.send();
    }

    fn light(&mut self) {
        let mut lit = false;
        for (address, over) in &self.lit {
            let mut monitors = self.monitors.iter().filter(|m| !m.gone);
            let monitor = monitors.find(|m| address[SCREEN.len()..] == m.name);
            if let Some(Monitor { id, .. }) = monitor
                && !over
                && !self.open.contains_key(address)
            {
                self.open.retain(|_, open| open.monitor != *id);
                self.open.insert(address.clone(), Open::on(id.clone()));
                lit = true;
            }
        }
        if lit {
            self.send();
        }
    }

    fn come_back(&mut self) {
        if self.opening || self.monitors.is_empty() {
            return;
        }
        let before = self.open.len();
        for (node, monitor) in std::mem::take(&mut self.returning) {
            let there = self.monitors.iter().any(|m| m.id == monitor && !m.gone);
            if there && self.open.values().all(|open| open.monitor != monitor) {
                let open = || Open::on(monitor);
                self.open.entry(node).or_insert_with(open);
            }
        }
        if self.open.len() != before {
            self.send();
        }
    }

    fn state_of(&self, address: &str, over: bool) -> News {
        let name = &address[SCREEN.len()..];
        let there = self.monitors.iter().any(|m| !m.gone && m.name == name);
        let open = self.open.get(address);
        let open = !over && open.is_some_and(|open| open.size.is_some());
        let trouble = (!there).then(|| format!("{name} is not connected."));
        News(format!("to {address}"), json!(open), trouble)
    }

    fn end(&mut self, result: Result<(), String>) {
        if result.is_err() {
            self.staged = None;
        }
        if let Some(show) = self.show.take() {
            (show.end)(result);
        }
    }

    fn close(&mut self, monitor: &str) {
        let open = &self.open;
        let shows = |node: &String| open.get(node).is_some_and(|open| open.monitor == monitor);
        if let Some(show) = &mut self.show {
            show.nodes.retain(|node, _| !shows(node));
            if open.len() == 1 && open.values().any(|window| window.monitor == monitor) {
                self.end(Ok(()));
            }
        }
        for (address, over) in &mut self.lit {
            *over |= self.open.get(address).is_some_and(|o| o.monitor == monitor);
        }
        self.open.retain(|_, open| open.monitor != monitor);
    }

    fn arrange(&mut self, now: Vec<Monitor>) {
        let lost = std::mem::replace(&mut self.monitors, now);
        if self.show.is_some() {
            return self.cast();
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
            Word::Quit => self.end(Ok(())),
            Word::Alive(ready) => {
                if let Some(answer) = self.answer.take() {
                    answer(ready || self.show.as_ref().is_none_or(|show| show.nodes.is_empty()));
                }
                return;
            }
            Word::Monitors(monitors) => {
                self.arrange(monitors);
                self.light();
                self.come_back();
            }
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
            Word::Presented(monitor) => {
                if let Some(open) = self.on(&monitor) {
                    open.presented = true;
                }
            }
            Word::Missed(monitor) => {
                if let Some(open) = self.on(&monitor) {
                    open.asks_anew = true;
                }
            }
            Word::Pointed {
                at,
                size,
                buttons,
                wheel,
            } => {
                if let Some(point) = &self.point {
                    point(at, buttons, size, wheel);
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

    pub fn on_pointer(&self, point: impl Fn([f64; 2], u8, [f64; 2], f64) + Send + 'static) {
        self.state().point = Some(Box::new(point));
    }

    pub fn monitors(&self) -> Vec<Monitor> {
        let state = self.state();
        if !state.real || !state.monitors.is_empty() {
            return state.monitors.clone();
        }
        drop(state);
        let Ok((mut child, mut words)) = helper::start::<Word>(&["windows"], Stdio::piped()) else {
            return vec![];
        };
        let first = words.next();
        let _ = child.wait();
        match first {
            Some(Ok(Word::Monitors(monitors))) => monitors,
            _ => vec![],
        }
    }

    pub fn press(&self, node: &str, monitor: &str) -> String {
        let mut state = self.state();
        let name = state.monitors.iter().find(|m| m.id == monitor);
        let address = name
            .map(|m| gemma::address::of(SCREEN, &m.name))
            .unwrap_or_default();
        let before = state.open.remove(node);
        if before.is_none_or(|open| open.monitor != monitor) {
            let mut taken = state.open.extract_if(.., |_, open| open.monitor == monitor);
            let taken = taken.next();
            if let Some(over) = taken.as_ref().and_then(|(old, _)| state.lit.get_mut(old)) {
                *over = true;
            }
            let open = taken.map_or_else(|| Open::on(monitor.to_owned()), |(_, open)| open);
            state.open.insert(node.to_owned(), open);
        }
        state.send();
        address
    }

    pub fn pose(&self, node: &str, monitors: Vec<Monitor>, open: Option<String>) {
        let mut state = self.state();
        state.monitors = monitors;
        let open = open.map(|monitor| (node.to_owned(), Open::on(monitor)));
        state.open = open.into_iter().collect();
        state.told();
    }

    pub fn close(&self) -> BTreeMap<String, String> {
        let mut state = self.state();
        let returning = std::mem::take(&mut state.returning);
        let State { open, lit, .. } = &mut *state;
        let closed = open.extract_if(.., |node, _| !lit.contains_key(node));
        let closed: BTreeMap<_, _> = closed.map(|(node, own)| (node, own.monitor)).collect();
        if !closed.is_empty() {
            state.send();
        }
        returning.into_iter().chain(closed).collect()
    }

    pub fn open_again(&self, closed: BTreeMap<String, String>) {
        let mut state = self.state();
        state.returning = closed;
        state.come_back();
    }

    pub fn leave(&self, project: &Path, mut closed: BTreeMap<String, String>) {
        closed.extend(self.close());
        let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        left.remove(project);
        if !closed.is_empty() {
            left.insert(project.to_owned(), closed);
        }
    }

    pub fn return_to(&self, project: &Path) {
        let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
        let mut state = self.state();
        state.returning = left.remove(project).unwrap_or_default();
        state.opening = true;
    }

    pub fn opened(&self) {
        let mut state = self.state();
        if std::mem::take(&mut state.opening) {
            state.come_back();
        }
    }

    pub fn follow(&self, watched: &Watched) {
        let mut state = self.state();
        let to = |control: &String| Some(control.strip_prefix("to ")?.to_owned());
        let lit = watched.controls.iter().filter_map(to);
        let lit = lit.filter(|address| address.starts_with(SCREEN));
        let old = std::mem::take(&mut state.lit);
        state.lit = lit
            .map(|address| {
                let over = old.get(&address).copied().unwrap_or_default();
                (address, over)
            })
            .collect();
        state.listed = watched.controls.contains(SCREEN);
        state
            .heard
            .retain(|control, _| !watched.fresh.contains(control));
        if old != state.lit {
            let State { open, lit, .. } = &mut *state;
            open.retain(|node, _| !old.contains_key(node) || lit.contains_key(node));
            state.send();
            state.light();
        }
        self.hold(&mut state);
    }

    pub fn news(&self) -> Vec<News> {
        let mut state = self.state();
        if state.monitors.is_empty() {
            return Vec::new();
        }
        let places = state.monitors.iter().filter(|monitor| !monitor.gone);
        let places: Vec<_> = places
            .map(
                |Monitor {
                     name,
                     place: [x, y, ..],
                     width,
                     height,
                     ..
                 }| {
                    json!({ "name": name, "x": x, "y": y, "width": width, "height": height })
                },
            )
            .collect();
        let listed = state
            .listed
            .then(|| News(SCREEN.into(), json!(places), None));
        let lit = state
            .lit
            .iter()
            .map(|(address, over)| state.state_of(address, *over));
        let mut news: Vec<_> = listed.into_iter().chain(lit).collect();
        news.retain(|news| state.heard.get(&news.0) != Some(news));
        state
            .heard
            .extend(news.iter().map(|news| (news.0.clone(), news.clone())));
        news
    }

    pub fn end(&self, result: Result<(), String>) {
        self.state().end(result);
    }

    pub fn checking(&self) -> bool {
        self.0.try_lock().is_ok_and(|state| state.answer.is_some())
    }

    pub fn check(&self, answer: fn(bool)) {
        let mut state = self.state();
        state.answer = Some(answer);
        if let Some(helper) = &mut state.helper {
            let _ = writeln!(helper.orders, "null");
        } else {
            state.hear(Word::Alive(false));
        }
    }

    pub fn play(&self) -> bool {
        !self.state().open.is_empty()
    }

    pub fn show(
        &self,
        nodes: BTreeMap<String, String>,
        end: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let end = Box::new(end);
        self.state().show = Some(Show { nodes, end });
    }

    pub fn stage(
        &self,
        nodes: BTreeMap<String, String>,
        end: impl FnOnce(Result<(), String>) + Send + 'static,
    ) {
        let mut state = self.state();
        if state.staged.as_ref() == Some(&nodes) {
            return;
        }
        state.staged = Some(nodes.clone());
        if nodes.is_empty() {
            let State { open, lit, .. } = &mut *state;
            open.retain(|node, _| lit.contains_key(node));
            state.send();
        }
        let end = Box::new(end);
        state.show = (!nodes.is_empty()).then_some(Show { nodes, end });
        state.cast();
    }

    pub fn presented(&self) -> BTreeSet<String> {
        self.state()
            .open
            .iter()
            .filter(|(_, open)| open.presented)
            .map(|(node, _)| node.clone())
            .collect()
    }

    pub fn hold_screens(&self, held: BTreeSet<String>) -> bool {
        let mut state = self.state();
        if state.held == held {
            return false;
        }
        state.held = held;
        true
    }

    pub fn tend(&self, nodes: &BTreeMap<&str, &str>) {
        let mut state = self.state();
        let before = state.open.len();
        let State {
            open,
            returning,
            lit,
            held,
            ..
        } = &mut *state;
        returning.retain(|node, _| nodes.contains_key(node.as_str()));
        open.retain(|node, _| {
            nodes.contains_key(node.as_str()) || lit.contains_key(node) || held.contains(node)
        });
        if state.open.len() != before {
            state.send();
        }
        state.tended = !nodes.is_empty() || !state.held.is_empty();
        self.hold(&mut state);
    }

    fn hold(&self, state: &mut State) {
        if !state.tended && !state.listed && state.lit.is_empty() {
            state.helper = None;
            state.monitors.clear();
            state.hear(Word::Alive(false));
        } else if state.real && state.helper.is_none() {
            self.start(state);
        }
    }

    fn start(&self, state: &mut State) {
        match serve(Arc::downgrade(&self.0)) {
            Ok(helper) => {
                state.helper = Some(helper);
                state.send();
            }
            Err(error) => {
                let message = format!("Gemma could not look for monitors: {error}");
                if gemma_start::watch::watching() {
                    state.end(Err(message));
                } else {
                    eprintln!("{message}");
                }
            }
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
        if started.elapsed() > SOON && !gemma_start::watch::watching() {
            self.start(&mut state);
        } else {
            state.open.clear();
            state.lit.values_mut().for_each(|over| *over = true);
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
        let open = state
            .open
            .iter()
            .filter(|(id, open)| !open.asks_anew && !state.held.contains(*id));
        let sizes: BTreeMap<_, _> = open
            .filter_map(|(node, open)| {
                let mut size = json!(open.size?);
                if !state.lit.contains_key(node) {
                    let monitor = state.monitors.iter().find(|m| m.id == open.monitor)?;
                    size["name"] = json!(monitor.name);
                }
                Some((node, size))
            })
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
                open.presented = false;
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
    let right = json!({"width": 100, "height": 50, "name": "right"});
    assert_eq!(windows.wants(), json!({"a": right}));
    windows.press("b", "right");
    assert_eq!(open(), json!({"b": "right"}));
    assert_eq!(windows.wants(), json!({"b": right}));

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
    let closed = windows.close();
    assert_eq!(open(), json!({}));
    windows.open_again(closed);
    assert_eq!(open(), json!({"a": "left"}));
    windows.leave(Path::new("own"), BTreeMap::new());
    windows.state().monitors.clear();
    windows.return_to(Path::new("own"));
    assert_eq!(open(), json!({}));
    windows.state().hear(monitors(&["left"]));
    assert_eq!(open(), json!({}));
    windows.opened();
    assert_eq!(open(), json!({"a": "left"}));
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
    let nodes = nodes.map(|(node, monitor)| (node.to_owned(), format!("screen:{monitor}")));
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

    let (told, ended) = std::sync::mpsc::channel();
    let nodes = [("a".into(), "".into()), ("b".into(), "".into())];
    windows.show(nodes.into(), move |end| told.send(end).unwrap());
    assert_eq!(places(&["left"]), json!({"a": "left"}));
    assert_eq!(places(&[]), json!({}));
    assert!(ended.try_recv().is_err());
    assert_eq!(places(&["left"]), json!({"a": "left"}));
    windows.state().hear(Word::Closed("left".into()));
    assert_eq!(ended.try_recv(), Ok(Ok(())));
}

#[test]
fn an_address_opens_a_monitor_until_someone_closes_it() {
    let windows = Windows::default();
    let monitors = |ids: &[&str]| {
        let monitors = ids.iter().map(|id| Monitor {
            id: (*id).into(),
            name: (*id).to_uppercase(),
            place: [0., 0., 50., 25.],
            width: 100,
            height: 50,
            gone: false,
        });
        windows.state().hear(Word::Monitors(monitors.collect()));
    };
    let follow = |controls: &[&str]| {
        windows.follow(&Watched {
            controls: controls.iter().map(|control| (*control).into()).collect(),
            fresh: Default::default(),
        });
        windows.shown()["open"].clone()
    };
    let news = |control: &str, value: Value, trouble: Option<&str>| {
        News(control.into(), value, trouble.map(str::to_owned))
    };
    let gone = |control| news(control, json!(false), Some("A is not connected."));
    follow(&["screen:", "to screen:A", "to midi:Desk"]);
    assert_eq!(windows.news(), []);
    monitors(&["b"]);
    let place = json!([{"name":"B","x":0.,"y":0.,"width":100,"height":50}]);
    assert_eq!(
        windows.news(),
        [news("screen:", place, None), gone("to screen:A")]
    );
    windows.tend(&BTreeMap::from([("node", "")]));
    windows.press("node", "b");
    assert_eq!(follow(&["to screen:A"]), json!({"node":"b"}));
    monitors(&["a", "b"]);
    assert_eq!(windows.news(), [news("to screen:A", json!(false), None)]);
    windows.state().hear(Word::Sized {
        monitor: "a".into(),
        width: 100,
        height: 50,
    });
    assert_eq!(windows.news(), [news("to screen:A", json!(true), None)]);
    windows.close();
    assert_eq!(windows.shown()["open"], json!({"screen:A":"a"}));
    windows.state().hear(Word::Escaped("a".into()));
    assert_eq!(windows.news(), [news("to screen:A", json!(false), None)]);
    assert_eq!(
        follow(&["to screen:A", "to screen:B"]),
        json!({"screen:B":"b"})
    );
    assert_eq!(follow(&["to screen:B"]), json!({"screen:B":"b"}));
    assert_eq!(follow(&["to screen:A"]), json!({"screen:A":"a"}));
}

#[test]
fn the_same_screen_can_be_requested_again_after_a_failure() {
    let windows = Windows::new(false);
    let screens = BTreeMap::from([("screen".to_owned(), "screen:".to_owned())]);
    windows.stage(screens.clone(), |_| {});
    windows.end(Err("The window could not be opened.".into()));
    let (send, receive) = std::sync::mpsc::channel();
    windows.stage(screens, move |result| send.send(result).unwrap());
    windows.end(Ok(()));
    assert_eq!(receive.try_recv(), Ok(Ok(())));
}
