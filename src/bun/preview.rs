use super::{Bun, Disabled, Interrupt, Plan, Response, Scripts, Session};
use crate::{Connection, Endpoint};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

struct Row {
    values: Box<RawValue>,
    media: Vec<Arc<Medium>>,
    plain: bool,
}

struct Medium {
    number: u64,
    data: Box<RawValue>,
    blocks: Vec<Arc<Vec<u8>>>,
    picture: bool,
}

type Rows = HashMap<String, Arc<Row>>;
pub type Rooms = Option<Arc<BTreeMap<String, [u32; 2]>>>;

const HIDDEN: usize = 256 << 20;

fn crowded<'a>(rows: &Rows, visible: impl Iterator<Item = &'a String>) -> bool {
    let visible: HashSet<_> = visible
        .filter_map(|id| rows.get(id))
        .map(Arc::as_ptr)
        .collect();
    let (seen, hidden): (Vec<_>, Vec<_>) = rows
        .values()
        .partition(|row| visible.contains(&Arc::as_ptr(row)));
    let seen = seen.iter().flat_map(|row| &row.media);
    let mut known: HashSet<_> = seen.map(|medium| medium.number).collect();
    let hidden = hidden.iter().flat_map(|row| &row.media);
    let hidden = hidden.filter(|medium| known.insert(medium.number));
    let blocks = hidden.flat_map(|medium| &medium.blocks);
    blocks.map(|block| block.len()).sum::<usize>() > HIDDEN
}

#[derive(Default)]
pub(super) struct Samples {
    rows: Rows,
    flowing: Arc<HashSet<Endpoint>>,
    last: u64,
    lost: bool,
    next: u64,
    actions: Arc<Mutex<Actions>>,
}

#[derive(Default)]
struct Actions {
    screens: HashMap<u64, (Weak<RawValue>, Value)>,
    released: Vec<u64>,
}

#[derive(Default)]
struct Offered {
    first: u64,
    count: u64,
    actions: Arc<Mutex<Actions>>,
}

impl Drop for Offered {
    fn drop(&mut self) {
        let mut actions = self.actions.lock().unwrap();
        for key in self.first..self.first + self.count {
            if !actions.screens.contains_key(&key) {
                actions.released.push(key);
            }
        }
    }
}

#[derive(Deserialize)]
struct Report {
    rows: Vec<(String, Box<RawValue>, Vec<u64>, bool)>,
    media: Vec<(u64, Box<RawValue>)>,
    blocks: Vec<(usize, bool)>,
    clock: Box<RawValue>,
    errors: BTreeMap<String, String>,
    channels: BTreeMap<String, String>,
    sample: Option<String>,
    flowing: Option<Vec<String>>,
    late: bool,
}

impl Samples {
    pub fn forget(&mut self, plan: &Plan, before: Option<&Plan>) {
        match before {
            Some(before) => plan.keep(&mut self.rows, before),
            None => self.lost = true,
        }
    }

    fn accept(&mut self, report: &mut Report, blocks: Vec<Vec<u8>>) {
        let mut known: HashMap<_, _> = self
            .rows
            .values()
            .flat_map(|row| {
                row.media
                    .iter()
                    .map(|medium| (medium.number, medium.clone()))
            })
            .collect();
        let mut blocks = blocks.into_iter().map(Arc::new);
        for ((number, data), (count, picture)) in
            report.media.drain(..).zip(report.blocks.drain(..))
        {
            self.last = self.last.max(number);
            let medium = Medium {
                number,
                data,
                blocks: blocks.by_ref().take(count).collect(),
                picture,
            };
            known.insert(number, Arc::new(medium));
        }
        for (id, values, media, plain) in report.rows.drain(..) {
            let media = media
                .into_iter()
                .filter_map(|number| known.get(&number).cloned())
                .collect();
            let row = Row {
                values,
                media,
                plain,
            };
            self.rows.insert(id, Arc::new(row));
        }
        if let Some(names) = report.flowing.take() {
            let mut names = names.into_iter();
            let ends = std::iter::from_fn(|| {
                Some(Endpoint {
                    node: names.next()?,
                    port: names.next()?,
                })
            });
            self.flowing = Arc::new(ends.collect());
        }
    }
}

fn decode<T: DeserializeOwned>(response: Response) -> Result<(T, Vec<Vec<u8>>), String> {
    let (json, blocks) = match response {
        Response::Json(json) => (json, Vec::new()),
        Response::Blocks { json, blocks } => (json, blocks),
        _ => return Err("Expected a JSON response".into()),
    };
    let value = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    Ok((value, blocks))
}

impl Bun {
    pub fn offered(&self, name: &str) -> Option<Value> {
        let hand = name.strip_prefix("$gemma.hand ")?;
        let key = hand.rsplit_once(' ')?.1.parse::<u64>().ok()?;
        let actions = self.samples.actions.lock().unwrap();
        actions.screens.get(&key).map(|(_, facts)| facts.clone())
    }

    pub fn snapshot(
        &mut self,
        visible: &[String],
        inspect: Option<&Connection>,
        layout: bool,
        whole: bool,
        asks: Asks,
    ) -> Result<Snapshot, String> {
        let fresh = std::mem::replace(&mut self.samples.lost, true);
        let mut later = std::mem::take(&mut self.later);
        later.retain(|id| !fresh && self.samples.rows.contains_key(id));
        let now: Vec<_> = visible.iter().filter(|id| !later.contains(*id)).collect();
        self.request(&json!(["draw", now, self.picks, whole, self.rooms, asks]))?;
        let offered = Offered {
            first: self.samples.next + 1,
            count: now.len() as u64,
            actions: self.samples.actions.clone(),
        };
        self.samples.next += offered.count;
        let released = {
            let mut actions = offered.actions.lock().unwrap();
            let mut released = std::mem::take(&mut actions.released);
            actions.screens.retain(|key, (display, _)| {
                if display.strong_count() == 0 {
                    released.push(*key);
                    return false;
                }
                true
            });
            released
        };
        let channels = std::mem::take(&mut self.channels);
        let response = self.request(&json!(["snapshot", {
            "channels": channels,
            "first": offered.first, "released": released,
            "visible": visible, "now": now, "inspect": inspect, "layout": layout, "picks": self.picks,
            "fresh": fresh, "last": self.samples.last, "whole": whole,
        }]))?;
        let (mut report, blocks): (Report, _) = decode(response)?;
        if report.blocks.iter().map(|(count, _)| count).sum::<usize>() != blocks.len() {
            return Err("Incomplete media in the display snapshot".into());
        }
        if fresh {
            self.samples.rows.clear();
        }
        self.samples.accept(&mut report, blocks);
        let rows = visible
            .iter()
            .map(|id| Some((id.clone(), self.samples.rows.get(id)?.clone())))
            .collect::<Option<_>>()
            .ok_or("Incomplete display snapshot")?;
        self.samples.lost = crowded(&self.samples.rows, visible.iter());
        Ok(Snapshot {
            root: self.root.clone(),
            scripts: self.scripts.clone(),
            budget: self.budget,
            session: self.session.clone(),
            resets: self.resets,
            setup: self.setup.clone(),
            plan: self.plan.as_ref().ok_or("No live plan")?.1.clone(),
            flowing: if layout {
                Arc::default()
            } else {
                self.samples.flowing.clone()
            },
            later,
            rows,
            offered,
            report,
        })
    }
}

pub(crate) struct Snapshot {
    root: PathBuf,
    scripts: Arc<Scripts>,
    budget: Option<Duration>,
    session: Arc<Session>,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Arc<Plan>,
    flowing: Arc<HashSet<Endpoint>>,
    later: HashSet<String>,
    rows: Vec<(String, Arc<Row>)>,
    offered: Offered,
    report: Report,
}

impl Snapshot {
    pub fn compare_ui(self, source: &str) -> Result<(PreviewFrame, PreviewFrame), String> {
        let mut renderer = Presenter::default();
        let old = renderer.render(&self, true)?;
        let drawing = renderer.runtime.clone().unwrap();
        let mut bun = drawing.lock().unwrap();
        bun.install_ui(source)?;
        let new = renderer.paint(&self, true, None, &mut bun)?;
        Ok((old, new))
    }

    fn frame(&self, shown: &Shown, waits: bool) -> Result<PreviewFrame, String> {
        let displays: BTreeMap<_, _> = self
            .rows
            .iter()
            .filter_map(|(id, _)| Some((id.clone(), shown.displays.get(id)?.clone())))
            .collect();
        if !waits && displays.len() < self.rows.len() {
            return Err("Incomplete display frame".into());
        }
        Ok(PreviewFrame {
            flowing: self.flowing.clone(),
            displays,
            parts: shown.parts.clone(),
            prints: shown.prints.clone(),
            channels: self.report.channels.clone(),
            sample: self.report.sample.clone(),
            errors: self.report.errors.clone(),
            looked: HashMap::new(),
            animate: false,
            late: self.report.late || waits,
            asks: Vec::new(),
            transitioning: false,
            settling: false,
            shows_clock: false,
            basis: Basis {
                origin: Some(Arc::new(Origin {
                    root: self.root.clone(),
                    scripts: self.scripts.clone(),
                    budget: self.budget,
                    session: self.session.clone(),
                    resets: self.resets,
                    setup: self.setup.clone(),
                    plan: self.plan.clone(),
                    clock: self.report.clock.clone(),
                })),
                rows: self.rows.iter().cloned().collect(),
            },
        })
    }
}

pub(crate) type Asks = Vec<(String, Vec<String>)>;

pub struct PreviewFrame {
    pub flowing: Arc<HashSet<Endpoint>>,
    pub displays: BTreeMap<String, Arc<RawValue>>,
    pub parts: Arc<HashMap<u32, Arc<RawValue>>>,
    pub prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
    pub channels: BTreeMap<String, String>,
    pub sample: Option<String>,
    pub errors: BTreeMap<String, String>,
    pub looked: HashMap<String, bool>,
    pub animate: bool,
    pub late: bool,
    pub(crate) asks: Asks,
    pub transitioning: bool,
    pub settling: bool,
    pub shows_clock: bool,
    pub basis: Basis,
}

#[derive(Clone, Default)]
pub struct Basis {
    origin: Option<Arc<Origin>>,
    rows: Rows,
}

struct Origin {
    root: PathBuf,
    scripts: Arc<Scripts>,
    budget: Option<Duration>,
    session: Arc<Session>,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Arc<Plan>,
    clock: Box<RawValue>,
}

impl Basis {
    pub fn update(&mut self, newer: Self) {
        if let Some(origin) = newer.origin {
            if let Some(before) = &self.origin {
                origin.plan.keep(&mut self.rows, &before.plan);
            }
            if crowded(&self.rows, newer.rows.keys()) {
                self.rows.clear();
            }
            self.rows.extend(newer.rows);
            self.origin = Some(origin);
        }
    }

    pub fn only(&self, id: &str) -> Option<Self> {
        let row = self.rows.get(id)?.clone();
        Some(Self {
            origin: self.origin.clone(),
            rows: HashMap::from([(id.to_owned(), row)]),
        })
    }

    fn snapshot(self) -> Option<Snapshot> {
        let origin = self.origin?;
        Some(Snapshot {
            root: origin.root.clone(),
            scripts: origin.scripts.clone(),
            budget: origin.budget,
            session: origin.session.clone(),
            resets: origin.resets,
            setup: origin.setup.clone(),
            plan: origin.plan.clone(),
            flowing: Arc::default(),
            later: HashSet::new(),
            rows: self.rows.into_iter().collect(),
            offered: Offered::default(),
            report: Report {
                rows: vec![],
                media: vec![],
                blocks: vec![],
                clock: origin.clock.clone(),
                errors: BTreeMap::new(),
                channels: BTreeMap::new(),
                sample: None,
                flowing: None,
                late: false,
            },
        })
    }
}

#[derive(Serialize)]
pub struct Ahead {
    pub begin: bool,
    pub steps: Vec<(Option<String>, Value)>,
}

#[derive(Default)]
struct Shown {
    rows: Rows,
    displays: HashMap<String, Arc<RawValue>>,
    parts: Arc<HashMap<u32, Arc<RawValue>>>,
    prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
}

type PaintedRow<'a> = (&'a str, &'a RawValue, Vec<u64>, bool);

#[derive(Serialize)]
struct Paint<'a> {
    first: u64,
    fresh: bool,
    whole: bool,
    clock: &'a RawValue,
    motion: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    windows: &'a Value,
    held: &'a [String],
    #[serde(skip_serializing_if = "Value::is_null")]
    popup: &'a Value,
    faces: &'a Value,
    visible: Vec<&'a str>,
    later: Vec<&'a str>,
    rows: Vec<PaintedRow<'a>>,
    media: Vec<(u64, &'a RawValue, Option<usize>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ahead: Option<&'a Ahead>,
}

#[derive(Deserialize)]
struct Painted {
    hands: Vec<(String, u64, f64)>,
    displays: HashMap<String, Arc<RawValue>>,
    parts: Vec<(u32, Arc<RawValue>)>,
    prints: Vec<(u32, Option<u64>)>,
    dropped: Vec<u32>,
    missing: Vec<u64>,
    asks: Asks,
    waits: bool,
    animate: bool,
    awake: bool,
    transitioning: bool,
    settling: bool,
}

#[derive(Default)]
pub struct Presenter {
    pub motion: bool,
    pub windows: Value,
    pub held: Vec<String>,
    pub popup: Value,
    pub faces: Arc<Value>,
    runtime: Option<Arc<Mutex<Bun>>>,
    plan: Option<Arc<Plan>>,
    shown: Option<Shown>,
    disabled: Disabled,
}

impl Presenter {
    pub fn steer(&mut self, basis: Basis, ahead: &Ahead) -> Result<PreviewFrame, String> {
        let snapshot = basis.snapshot().ok_or("No frame to start from")?;
        if ahead.begin {
            self.render(&snapshot, false)?;
        }
        self.show(&snapshot, false, Some(ahead))
    }

    pub(crate) fn render(
        &mut self,
        snapshot: &Snapshot,
        whole: bool,
    ) -> Result<PreviewFrame, String> {
        self.show(snapshot, whole, None)
    }

    fn show(
        &mut self,
        snapshot: &Snapshot,
        whole: bool,
        ahead: Option<&Ahead>,
    ) -> Result<PreviewFrame, String> {
        if self.runtime.is_none() && snapshot.rows.is_empty() && !whole && ahead.is_none() {
            return snapshot.frame(&Shown::default(), false);
        }
        loop {
            self.prepare(snapshot)?;
            let runtime = self.runtime.clone().unwrap();
            let mut bun = runtime.lock().unwrap();
            let result = self.paint(snapshot, whole, ahead, &mut bun);
            if !self.disabled.add(&bun.interrupt, &snapshot.plan) {
                bun.follow()?;
                return result;
            }
        }
    }

    fn prepare(&mut self, snapshot: &Snapshot) -> Result<(), String> {
        let moved = |bun: &Bun| !Arc::ptr_eq(&bun.session, &snapshot.session);
        let reset = |bun: &Bun| moved(bun) || bun.resets != snapshot.resets;
        let current = self.runtime.as_ref().map(|bun| bun.lock().unwrap());
        if current.as_deref().is_some_and(reset) {
            self.disabled = Disabled::default();
            self.plan = None;
            self.shown = None;
        }
        let restart = current.as_deref().is_none_or(|bun| {
            moved(bun)
                || bun.setup.len() > snapshot.setup.len()
                || bun.interrupt.0.0.lock().unwrap().broken
        });
        drop(current);
        if restart {
            let interrupt = Interrupt::default();
            snapshot.session.joins(&interrupt);
            if let Some(budget) = snapshot.budget {
                interrupt.watch(budget);
            }
            self.runtime = Some(Arc::new(Mutex::new(Bun {
                root: snapshot.root.clone(),
                scripts: snapshot.scripts.clone(),
                prelude: String::new(),
                ui: String::new(),
                budget: snapshot.budget,
                interrupt,
                pipes: None,
                session: snapshot.session.clone(),
                aside: false,
                resets: snapshot.resets,
                setup: snapshot.setup.clone(),
                plan: None,
                samples: Samples::default(),
                picks: Vec::new(),
                rooms: None,
                channels: Vec::new(),
                later: HashSet::new(),
                disabled: Disabled::default(),
                restarted: false,
                starts: 0,
                core: String::new(),
            })));
            self.plan = None;
            self.shown = None;
        }
        let mut bun = self.runtime.as_ref().unwrap().lock().unwrap();
        if bun.pipes.is_none()
            && let Err(error) = bun.spawn()
        {
            bun.stop();
            return Err(error);
        }
        bun.follow()?;
        if bun.resets != snapshot.resets {
            bun.request(&json!(["forget"]))?;
            bun.resets = snapshot.resets;
        }
        if !Arc::ptr_eq(&bun.setup[0], &snapshot.setup[0]) {
            let init: Value =
                serde_json::from_slice(&snapshot.setup[0]).map_err(|e| e.to_string())?;
            bun.request(&json!(["installUi", init[1]["ui"]]))?;
        }
        for command in &snapshot.setup[bun.setup.len()..] {
            bun.forward(command)?;
            Arc::make_mut(&mut bun.setup).push(command.clone());
        }
        bun.setup = snapshot.setup.clone();
        if self
            .plan
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &snapshot.plan))
        {
            let request = snapshot.plan.request("previewPlan", self.plan.as_deref());
            bun.forward(&request)?;
            self.disabled.keep(&snapshot.plan);
            if self.plan.is_none() {
                for request in self.disabled.requests() {
                    bun.forward(&request)?;
                }
            }
            let before = self.plan.replace(snapshot.plan.clone());
            if let Some((shown, before)) = self.shown.as_mut().zip(before) {
                snapshot.plan.keep(&mut shown.rows, &before);
                snapshot.plan.keep(&mut shown.displays, &before);
            }
        }
        Ok(())
    }

    fn paint(
        &mut self,
        snapshot: &Snapshot,
        whole: bool,
        ahead: Option<&Ahead>,
        bun: &mut Bun,
    ) -> Result<PreviewFrame, String> {
        let crowded = |shown: &Shown| crowded(&shown.rows, snapshot.rows.iter().map(|(id, _)| id));
        let previous = self.shown.take().filter(|shown| !whole && !crowded(shown));
        let fresh = previous.is_none();
        let mut shown = previous.unwrap_or_default();
        let held: HashSet<_> = shown
            .rows
            .values()
            .flat_map(|row| &row.media)
            .map(|medium| medium.number)
            .collect();
        let waits = |id: &str| snapshot.later.contains(id) && shown.displays.contains_key(id);
        let now = snapshot.rows.iter().filter(|(id, _)| !waits(id));
        let later = snapshot.rows.iter().map(|(id, _)| id.as_str());
        let later = later.filter(|id| waits(id)).collect();
        let changes =
            |(id, row): &&(String, _)| shown.rows.get(id).is_none_or(|old| !Arc::ptr_eq(old, row));
        let changed: Vec<_> = now.clone().filter(changes).collect();
        let looked = now.clone().map(|row| (row.0.clone(), changes(&row)));
        let mut looked: HashMap<_, _> = looked.collect();
        let report = &snapshot.report;
        let known: BTreeMap<_, _> = snapshot
            .rows
            .iter()
            .flat_map(|(_, row)| &row.media)
            .map(|medium| (medium.number, medium))
            .collect();
        let mut wanted: Vec<_> = known
            .values()
            .filter(|medium| !held.contains(&medium.number))
            .map(|medium| (medium, !medium.picture))
            .collect();
        let steady = Ahead {
            begin: false,
            steps: Vec::new(),
        };
        let mut paint = Paint {
            first: snapshot.offered.first,
            fresh,
            whole,
            clock: &report.clock,
            motion: self.motion,
            windows: &self.windows,
            held: &self.held,
            popup: &self.popup,
            faces: &self.faces,
            visible: now.map(|(id, _)| id.as_str()).collect(),
            later,
            rows: changed
                .iter()
                .map(|(id, row)| {
                    let media = row.media.iter().map(|medium| medium.number);
                    (id.as_str(), &*row.values, media.collect(), row.plain)
                })
                .collect(),
            media: vec![],
            ahead,
        };
        let (mut animate, mut transitioning, mut settling) = (false, false, false);
        let (mut asks, mut waits) = (Vec::new(), false);
        let shows_clock = loop {
            let mut blocks: Vec<&[u8]> = Vec::new();
            for (medium, lent) in wanted {
                let first = lent.then_some(blocks.len());
                if lent {
                    blocks.extend(medium.blocks.iter().map(|block| block.as_slice()));
                }
                paint.media.push((medium.number, &medium.data, first));
            }
            let operation = if ahead.is_some() {
                "paintAhead"
            } else {
                "paintSnapshot"
            };
            let mut request =
                serde_json::to_vec(&(operation, &paint)).map_err(|e| e.to_string())?;
            request.push(b'\n');
            let (painted, blocks): (Painted, _) = decode(bun.forward_blocks(&request, &blocks)?)?;
            animate |= painted.animate;
            transitioning |= painted.transitioning;
            settling |= painted.settling;
            asks.extend(painted.asks);
            waits |= painted.waits;
            looked.extend(painted.displays.keys().map(|id| (id.clone(), true)));
            if !painted.hands.is_empty() {
                let mut actions = snapshot.offered.actions.lock().unwrap();
                for (id, key, now) in painted.hands {
                    if let Some(display) = painted.displays.get(&id) {
                        let facts = json!({
                            "now": now,
                            "still": !self.motion,
                            "windows": self.windows,
                            "pulled": self.held.contains(&id),
                            "opened": self.popup.get("key").filter(|_| self.popup["node"] == id),
                            "asked": self.faces.get(&id),
                        });
                        actions
                            .screens
                            .insert(key, (Arc::downgrade(display), facts));
                    }
                }
            }
            shown.displays.extend(painted.displays);
            if !painted.parts.is_empty() || !painted.dropped.is_empty() {
                let parts = Arc::make_mut(&mut shown.parts);
                parts.extend(painted.parts);
                let prints = Arc::make_mut(&mut shown.prints);
                let mut blocks = blocks.into_iter().map(Arc::new);
                for (part, number) in painted.prints {
                    let bytes = match number {
                        Some(number) => known.get(&number).and_then(|m| m.blocks.first().cloned()),
                        None => blocks.next(),
                    };
                    prints.insert(part, bytes.ok_or("A picture of the display is missing")?);
                }
                for number in painted.dropped {
                    parts.remove(&number);
                    prints.remove(&number);
                }
            }
            if painted.missing.is_empty() {
                break painted.awake;
            }
            let missing = painted.missing.iter();
            wanted = missing
                .map(|number| Some((known.get(number)?, true)))
                .collect::<Option<_>>()
                .ok_or("A picture of the display is missing")?;
            paint.fresh = false;
            paint.rows.clear();
            paint.media.clear();
            paint.ahead = ahead.is_some().then_some(&steady);
        };
        let rows = changed.into_iter();
        shown
            .rows
            .extend(rows.map(|(id, row)| (id.clone(), row.clone())));
        let frame = PreviewFrame {
            looked,
            animate,
            transitioning,
            settling,
            shows_clock,
            asks,
            ..snapshot.frame(&shown, waits)?
        };
        self.shown = (!whole).then_some(shown);
        Ok(frame)
    }
}
