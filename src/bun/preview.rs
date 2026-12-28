mod remote;
use super::{Bun, Disabled, Interrupt, Plan, Response, Scripts, Session};
use crate::{Connection, Endpoint};
pub use remote::RemoteCards;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Index,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

struct Row {
    remote: bool,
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

#[derive(Clone, PartialEq, Default)]
pub struct PreviewView {
    pub motion: bool,
    pub windows: Value,
    pub held: Option<String>,
    pub popup: Value,
    pub faces: Arc<Value>,
}

#[derive(Clone, Default)]
pub struct PreviewTicket {
    revision: u64,
    again: Arc<[String]>,
}

struct Watching {
    starts: u64,
    resets: usize,
    visible: Vec<String>,
    picks: Vec<usize>,
    view: PreviewView,
    revision: u64,
}

#[derive(Default)]
pub(super) struct Samples {
    checks: Option<std::collections::BTreeSet<String>>,
    remote: Option<Box<RemoteCards>>,
    watching: Option<Watching>,
    rows: Rows,
    flowing: Arc<HashSet<Endpoint>>,
    last: u64,
    lost: bool,
    next: u64,
    actions: Arc<Mutex<Actions>>,
}

#[derive(Default)]
struct Actions {
    remote: HashMap<u64, (String, Arc<Row>)>,
    screens: HashMap<u64, (Vec<Weak<RawValue>>, Value)>,
    released: Vec<u64>,
}

#[derive(Default)]
struct Offered {
    remote: bool,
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
    selected: Option<Vec<String>>,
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
        self.watching = None;
        match before {
            Some(before) => plan.keep(&mut self.rows, before),
            None => self.lost = true,
        }
    }

    fn accept(&mut self, report: &mut Report, blocks: Vec<Vec<u8>>) {
        let mut known: HashMap<_, _> = if report.rows.iter().all(|row| row.2.is_empty()) {
            HashMap::new()
        } else {
            self.rows
                .values()
                .flat_map(|row| {
                    row.media
                        .iter()
                        .map(|medium| (medium.number, medium.clone()))
                })
                .collect()
        };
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
                remote: false,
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
    pub fn offered(&self, name: &str) -> Option<(Option<Arc<RawValue>>, Value)> {
        let hand = name.strip_prefix("$gemma.hand ")?;
        let key = hand.rsplit_once(' ')?.1.parse::<u64>().ok()?;
        let actions = self.samples.actions.lock().unwrap();
        let (displays, facts) = actions.screens.get(&key)?;
        Some((displays.iter().find_map(Weak::upgrade), facts.clone()))
    }

    pub fn snapshot(
        &mut self,
        visible: &[String],
        inspect: Option<&Connection>,
        layout: bool,
        whole: bool,
        asks: Asks,
        request: Option<&(PreviewView, PreviewTicket)>,
    ) -> Result<Snapshot, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let revision = NEXT.fetch_add(1, Ordering::Relaxed);
        let fresh = std::mem::replace(&mut self.samples.lost, true);
        let mut later = std::mem::take(&mut self.later);
        later.retain(|id| !fresh && self.samples.rows.contains_key(id));
        let watching = self.samples.watching.take();
        let follow = request.filter(|_| !layout && !whole && later.is_empty() && inspect.is_none());
        let prior = follow
            .zip(watching.as_ref())
            .filter(|((view, ticket), old)| {
                !fresh
                    && asks.is_empty()
                    && old.revision == ticket.revision
                    && old.starts == self.starts
                    && old.resets == self.resets
                    && &old.view == view
                    && old.picks == self.picks
                    && old.visible == visible
            })
            .map(|((_, ticket), _)| ticket);
        let repeat = prior.is_some();
        let again = prior.map(|ticket| ticket.again.as_ref());
        let now = (!repeat).then(|| {
            visible
                .iter()
                .filter(|id| !later.contains(*id))
                .collect::<Vec<_>>()
        });
        let starts = self.starts;
        self.request(&json!(["draw", now, self.picks, whole, asks, again]))?;
        let mut offered = Offered {
            remote: self.samples.remote.is_some(),
            first: self.samples.next + 1,
            count: 0,
            actions: self.samples.actions.clone(),
        };
        self.samples.next += visible.len() as u64;
        let released = {
            let mut actions = offered.actions.lock().unwrap();
            let mut released = std::mem::take(&mut actions.released);
            actions.screens.retain(|key, (displays, _)| {
                displays.retain(|display| display.strong_count() > 0);
                if displays.is_empty() {
                    released.push(*key);
                }
                !displays.is_empty()
            });
            for key in &released {
                actions.remote.remove(key);
            }
            released
        };
        let channels = std::mem::take(&mut self.channels);
        let response = self.request(&json!(["snapshot", {
            "checks":self.samples.checks,
            "channels": channels,
            "first": offered.first, "released": released,
            "visible": (!repeat).then_some(visible), "now": now, "inspect": inspect, "layout": layout, "picks": self.picks,
            "fresh": fresh, "last": self.samples.last, "whole": whole,
        }]))?;
        if repeat && self.starts != starts {
            self.channels = channels;
            return self.snapshot(visible, inspect, layout, whole, asks, request);
        }
        let (mut report, blocks): (Report, _) = decode(response)?;
        if report.blocks.iter().map(|(count, _)| count).sum::<usize>() != blocks.len() {
            return Err("Incomplete media in the display snapshot".into());
        }
        if fresh {
            self.samples.rows.clear();
        }
        let parent = report
            .selected
            .as_ref()
            .and(prior)
            .map(|ticket| ticket.revision);
        let selected = report.selected.take();
        let ids = selected.as_deref().unwrap_or(visible);
        offered.count = now.as_ref().map_or(ids.len(), Vec::len) as u64;
        self.samples.accept(&mut report, blocks);
        let remote = self.samples.remote.as_deref();
        let mut flowing = self.samples.flowing.clone();
        if let Some(remote) = remote {
            report.errors.retain(|id, _| !remote.rows.contains_key(id));
            report.errors.extend(remote.errors.clone());
            if let Some((wire, sample)) = &remote.sample
                && Some(wire) == inspect
            {
                report.sample = Some(sample.clone());
            }
            if !layout {
                let flowing = Arc::make_mut(&mut flowing);
                flowing.retain(|end| !remote.rows.contains_key(&end.node));
                flowing.extend(remote.flowing.iter().cloned());
            }
        }
        let rows = ids
            .iter()
            .map(|id| {
                Some((
                    id.clone(),
                    remote
                        .and_then(|r| r.rows.get(id))
                        .or_else(|| self.samples.rows.get(id))?
                        .clone(),
                ))
            })
            .collect::<Option<_>>()
            .ok_or("Incomplete display snapshot")?;
        self.samples.lost = parent.is_none() && crowded(&self.samples.rows, visible.iter());
        if let Some((view, _)) = follow {
            let mut next = watching.filter(|_| repeat).unwrap_or_else(|| Watching {
                starts: self.starts,
                resets: self.resets,
                visible: visible.to_vec(),
                picks: self.picks.clone(),
                view: view.clone(),
                revision,
            });
            next.revision = revision;
            self.samples.watching = Some(next);
        }
        Ok(Snapshot {
            revision,
            parent,
            root: self.root.clone(),
            scripts: self.scripts.clone(),
            budget: self.budget,
            session: self.session.clone(),
            resets: self.resets,
            setup: self.setup.clone(),
            plan: self.plan.as_ref().ok_or("No live plan")?.1.clone(),
            flowing: if layout { Arc::default() } else { flowing },
            later,
            rows,
            offered,
            report,
        })
    }
}

pub(crate) struct Snapshot {
    revision: u64,
    parent: Option<u64>,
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
        let presenter = Presenter::default();
        let look = presenter.look(&self, true, None);
        let mut easel = Easel::default();
        let shares = self.distribute(1, |_| 0);
        let old = easel.show(0, &look, &shares[0])?;
        let drawing = easel.runtime.clone().unwrap();
        let mut bun = drawing.lock().unwrap();
        bun.install_ui(source)?;
        let new = easel.paint(0, &look, &shares[0], &mut bun)?;
        Ok((self.frame(vec![old])?, self.frame(vec![new])?))
    }

    fn distribute(&self, count: usize, seat: impl Fn(&str) -> usize) -> Vec<Share<'_>> {
        let mut shares = vec![Share::default(); count];
        let mut ticket = self.offered.first;
        for row in &self.rows {
            let share = &mut shares[seat(&row.0)];
            share.rows.push(row);
            if !self.later.contains(&row.0) {
                share.tickets.push(ticket);
                ticket += 1;
            }
        }
        shares
    }

    fn frame(&self, mut sheets: Vec<Sheet>) -> Result<PreviewFrame, String> {
        let mut displays = BTreeMap::new();
        for sheet in &mut sheets {
            displays.append(&mut sheet.displays);
        }
        let any = |part: fn(&Sheet) -> bool| sheets.iter().any(part);
        let late = displays.len() < self.rows.len() || any(|sheet| sheet.waits);
        let late = self.report.late || late;
        Ok(PreviewFrame {
            flowing: self.flowing.clone(),
            displays,
            channels: self.report.channels.clone(),
            sample: self.report.sample.clone(),
            errors: self.report.errors.clone(),
            animate: any(|sheet| sheet.animate),
            late,
            transitioning: any(|sheet| sheet.transitioning),
            settling: any(|sheet| sheet.settling),
            shows_clock: any(|sheet| sheet.shows_clock),
            parts: Numbered(sheets.iter().map(|sheet| sheet.parts.clone()).collect()),
            prints: Numbered(sheets.iter().map(|sheet| sheet.prints.clone()).collect()),
            looked: sheets
                .iter_mut()
                .flat_map(|sheet| sheet.looked.drain())
                .collect(),
            asks: sheets
                .iter_mut()
                .flat_map(|sheet| sheet.asks.drain(..))
                .collect(),
            basis: Basis {
                revision: self.revision,
                parent: self.parent,
                again: (!late).then(|| {
                    sheets
                        .iter_mut()
                        .flat_map(|sheet| sheet.again.drain(..))
                        .collect()
                }),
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

#[derive(Clone)]
pub struct Numbered<T>(Vec<Arc<HashMap<u32, T>>>);

impl<T> Default for Numbered<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> From<HashMap<u32, T>> for Numbered<T> {
    fn from(all: HashMap<u32, T>) -> Self {
        Self(vec![Arc::new(all)])
    }
}

impl<T> Numbered<T> {
    pub fn get(&self, number: &u32) -> Option<&T> {
        self.0.iter().find_map(|part| part.get(number))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u32, &T)> {
        self.0.iter().flat_map(|part| part.iter())
    }
}

impl<T> Index<&u32> for Numbered<T> {
    type Output = T;

    fn index(&self, number: &u32) -> &T {
        self.get(number).expect("a numbered part")
    }
}

pub struct PreviewFrame {
    pub flowing: Arc<HashSet<Endpoint>>,
    pub displays: BTreeMap<String, Arc<RawValue>>,
    pub parts: Numbered<Arc<RawValue>>,
    pub prints: Numbered<Arc<Vec<u8>>>,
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
    again: Option<Arc<[String]>>,
    revision: u64,
    parent: Option<u64>,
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
    pub fn ticket(&self) -> PreviewTicket {
        self.again
            .as_ref()
            .map_or_else(PreviewTicket::default, |again| PreviewTicket {
                revision: self.revision,
                again: again.clone(),
            })
    }

    pub fn defer(&mut self) {
        self.again = None;
    }

    pub fn accepts(&self, newer: &Self) -> bool {
        newer.origin.is_none()
            || newer.revision > self.revision
                && newer
                    .parent
                    .is_none_or(|parent| self.again.is_some() && parent == self.revision)
    }

    pub fn update(&mut self, newer: Self) -> bool {
        if !self.accepts(&newer) {
            self.defer();
            return false;
        }
        if let Some(origin) = newer.origin {
            if let Some(before) = &self.origin {
                origin.plan.keep(&mut self.rows, &before.plan);
            }
            if newer.parent.is_none() && crowded(&self.rows, newer.rows.keys()) {
                self.rows.clear();
            }
            self.rows.extend(newer.rows);
            self.origin = Some(origin);
            self.revision = newer.revision;
            self.again = newer.again;
        }
        true
    }

    pub fn only(&self, id: &str) -> Option<Self> {
        let row = self.rows.get(id)?.clone();
        Some(Self {
            origin: self.origin.clone(),
            rows: HashMap::from([(id.to_owned(), row)]),
            ..Self::default()
        })
    }

    fn snapshot(self) -> Option<Snapshot> {
        let origin = self.origin?;
        Some(Snapshot {
            revision: self.revision,
            parent: None,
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
                selected: None,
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
    lane: [usize; 2],
    tickets: &'a [u64],
    fresh: bool,
    whole: bool,
    clock: &'a RawValue,
    motion: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    windows: &'a Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    held: Option<&'a str>,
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
    again: Vec<String>,
    hands: Vec<(String, u64, f64)>,
    recovered: Vec<String>,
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

const EASELS: usize = 3;
const FACES: usize = 16;

static OPEN: LazyLock<usize> = LazyLock::new(|| {
    let cores = thread::available_parallelism().map_or(1, |cores| cores.get());
    (cores / 2).clamp(1, EASELS)
});

#[derive(Default)]
pub struct Presenter {
    pub motion: bool,
    pub windows: Value,
    pub held: Option<String>,
    pub popup: Value,
    pub faces: Arc<Value>,
    easels: Vec<Easel>,
    seats: HashMap<String, usize>,
    plan: Option<Arc<Plan>>,
}

#[derive(Default)]
struct Easel {
    runtime: Option<Arc<Mutex<Bun>>>,
    plan: Option<Arc<Plan>>,
    shown: Option<Shown>,
    disabled: Disabled,
}

struct Look<'a> {
    snapshot: &'a Snapshot,
    motion: bool,
    windows: &'a Value,
    held: Option<&'a str>,
    popup: &'a Value,
    faces: &'a Value,
    whole: bool,
    ahead: Option<&'a Ahead>,
}

#[derive(Default)]
struct Sheet {
    again: Vec<String>,
    displays: BTreeMap<String, Arc<RawValue>>,
    parts: Arc<HashMap<u32, Arc<RawValue>>>,
    prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
    looked: HashMap<String, bool>,
    asks: Asks,
    waits: bool,
    animate: bool,
    transitioning: bool,
    settling: bool,
    shows_clock: bool,
}

#[derive(Clone, Default)]
struct Share<'a> {
    rows: Vec<&'a (String, Arc<Row>)>,
    tickets: Vec<u64>,
}

impl Presenter {
    pub fn steer(&mut self, basis: Basis, ahead: &Ahead) -> Result<PreviewFrame, String> {
        let snapshot = basis.snapshot().ok_or("No frame to start from")?;
        if ahead.begin {
            self.seats.clear();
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

    fn look<'a>(
        &'a self,
        snapshot: &'a Snapshot,
        whole: bool,
        ahead: Option<&'a Ahead>,
    ) -> Look<'a> {
        Look {
            snapshot,
            motion: self.motion,
            windows: &self.windows,
            held: self.held.as_deref(),
            popup: &self.popup,
            faces: &self.faces,
            whole,
            ahead,
        }
    }

    fn seat<'a>(&mut self, snapshot: &'a Snapshot) -> Vec<Share<'a>> {
        if let Some(before) = self.plan.replace(snapshot.plan.clone()) {
            snapshot.plan.keep(&mut self.seats, &before);
        }
        if snapshot.parent.is_some()
            && snapshot.rows.iter().all(|(id, _)| {
                self.seats
                    .get(id)
                    .is_some_and(|seat| *seat < self.easels.len())
            })
        {
            return snapshot.distribute(self.easels.len(), |id| self.seats[id]);
        }
        let mut taken = vec![0; *OPEN];
        for seat in self.seats.values() {
            taken[*seat] += 1;
        }
        for (id, _) in &snapshot.rows {
            self.seats.entry(id.clone()).or_insert_with(|| {
                let open = taken.len().min(taken.iter().sum::<usize>() / FACES + 1);
                let seat = (0..open).min_by_key(|seat| taken[*seat]).unwrap();
                taken[seat] += 1;
                seat
            });
        }
        let last = self.seats.values().max().copied();
        snapshot.distribute(last.unwrap_or(0) + 1, |id| self.seats[id])
    }

    fn show(
        &mut self,
        snapshot: &Snapshot,
        whole: bool,
        ahead: Option<&Ahead>,
    ) -> Result<PreviewFrame, String> {
        let alone = whole || ahead.is_some();
        if self.easels.is_empty() && snapshot.rows.is_empty() && !alone {
            return snapshot.frame(vec![]);
        }
        let shares = if alone {
            snapshot.distribute(1, |_| 0)
        } else {
            self.seat(snapshot)
        };
        self.easels.resize_with(shares.len(), Easel::default);
        let mut easels = std::mem::take(&mut self.easels);
        let look = self.look(snapshot, whole, ahead);
        let mut sheets: Vec<_> = shares.iter().map(|_| None).collect();
        thread::scope(|scope| {
            let look = &look;
            let lanes = easels.iter_mut().zip(&shares).zip(&mut sheets);
            let mut work = lanes
                .enumerate()
                .filter(|(_, ((_, share), _))| snapshot.parent.is_none() || !share.rows.is_empty());
            let first = work.next();
            for (lane, ((easel, share), sheet)) in work {
                scope.spawn(move || *sheet = Some(easel.show(lane, look, share)));
            }
            if let Some((lane, ((easel, share), sheet))) = first {
                *sheet = Some(easel.show(lane, look, share));
            }
        });
        self.easels = easels;
        snapshot.frame(
            sheets
                .into_iter()
                .map(|sheet| sheet.unwrap_or_else(|| Ok(Sheet::default())))
                .collect::<Result<_, _>>()?,
        )
    }
}

impl Easel {
    fn show(&mut self, lane: usize, look: &Look, share: &Share) -> Result<Sheet, String> {
        loop {
            self.prepare(look.snapshot)?;
            let runtime = self.runtime.clone().unwrap();
            let mut bun = runtime.lock().unwrap();
            let result = self.paint(lane, look, share, &mut bun);
            if !self.disabled.add(&bun.interrupt, &look.snapshot.plan) {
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
                channels: Vec::new(),
                later: HashSet::new(),
                disabled: Disabled::default(),
                restarted: false,
                starts: 0,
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
        lane: usize,
        look: &Look,
        share: &Share,
        bun: &mut Bun,
    ) -> Result<Sheet, String> {
        let Look {
            snapshot,
            whole,
            ahead,
            ..
        } = *look;
        let Share {
            rows: share,
            tickets,
        } = share;
        let crowded = |shown: &Shown| {
            snapshot.parent.is_none() && crowded(&shown.rows, share.iter().map(|(id, _)| id))
        };
        let previous = self.shown.take().filter(|shown| !whole && !crowded(shown));
        let fresh = previous.is_none();
        let mut shown = previous.unwrap_or_default();
        let held: HashSet<_> = if share.iter().all(|(_, row)| row.media.is_empty()) {
            HashSet::new()
        } else {
            shown
                .rows
                .values()
                .flat_map(|row| &row.media)
                .map(|medium| medium.number)
                .collect()
        };
        let waits = |(id, _): &&(String, _)| snapshot.later.contains(id);
        let now = share.iter().copied().filter(|row| !waits(row));
        let later = share.iter().copied().filter(waits);
        let later = later.map(|(id, _)| id.as_str()).collect();
        let changes =
            |(id, row): &&(String, _)| shown.rows.get(id).is_none_or(|old| !Arc::ptr_eq(old, row));
        let changed: Vec<_> = now.clone().filter(changes).collect();
        let looked = now.clone().map(|row| (row.0.clone(), changes(&row)));
        let mut looked: HashMap<_, _> = looked.collect();
        let report = &snapshot.report;
        let known: BTreeMap<_, _> = share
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
            lane: [lane, EASELS],
            tickets,
            fresh,
            whole,
            clock: &report.clock,
            motion: look.motion,
            windows: look.windows,
            held: look.held,
            popup: look.popup,
            faces: look.faces,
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
        let (shows_clock, again) = loop {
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
            self.disabled
                .0
                .retain(|old| !old.display || !painted.recovered.contains(&old.step.id));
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
                            "still": !look.motion,
                            "windows": look.windows,
                            "pulled": look.held == Some(id.as_str()),
                            "opened": look.popup.get("key").filter(|_| look.popup["node"] == id),
                            "asked": look.faces.get(&id),
                        });
                        if snapshot.offered.remote
                            && let Some((_, row)) =
                                share.iter().find(|(node, row)| node == &id && row.remote)
                        {
                            actions.remote.insert(key, (id.clone(), row.clone()));
                        }
                        let screen = actions.screens.entry(key).or_default();
                        screen.0.push(Arc::downgrade(display));
                        screen.1 = facts;
                    }
                }
            }
            shown.displays.extend(painted.displays);
            if !painted.parts.is_empty() || !painted.dropped.is_empty() {
                let parts = Arc::make_mut(&mut shown.parts);
                parts.extend(painted.parts);
                for number in &painted.dropped {
                    parts.remove(number);
                }
            }
            if !painted.prints.is_empty() || !painted.dropped.is_empty() {
                let prints = Arc::make_mut(&mut shown.prints);
                let mut blocks = blocks.into_iter().map(Arc::new);
                for (part, number) in painted.prints {
                    let bytes = match number {
                        Some(number) => known.get(&number).and_then(|m| m.blocks.first().cloned()),
                        None => blocks.next(),
                    };
                    prints.insert(part, bytes.ok_or("A picture of the display is missing")?);
                }
                for number in &painted.dropped {
                    prints.remove(number);
                }
            }
            if painted.missing.is_empty() {
                break (painted.awake, painted.again);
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
        let displays = share
            .iter()
            .filter_map(|(id, _)| Some((id.clone(), shown.displays.get(id)?.clone())));
        let sheet = Sheet {
            again,
            displays: displays.collect(),
            parts: shown.parts.clone(),
            prints: shown.prints.clone(),
            looked,
            asks,
            waits,
            animate,
            transitioning,
            settling,
            shows_clock,
        };
        self.shown = (!whole).then_some(shown);
        Ok(sheet)
    }
}
