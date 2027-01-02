mod remote;
use super::{Bun, Plan, Response};
use crate::{Connection, Endpoint};
pub use remote::RemoteCards;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Index,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[derive(Clone, PartialEq, Default, Deserialize, Serialize)]
pub struct PreviewView {
    pub density: Option<f32>,
    pub rate: Option<f64>,
    pub motion: bool,
    pub touch: u64,
    pub windows: Value,
    pub held: Option<String>,
    pub popup: Value,
    pub faces: Arc<Value>,
    #[serde(skip)]
    pub groups: crate::SharedList<crate::NodeGroup>,
}

#[derive(Clone, Default)]
pub struct PreviewTicket {
    revision: u64,
    again: Arc<[String]>,
}

struct Watching {
    layout: bool,
    starts: u64,
    resets: usize,
    visible: Arc<[String]>,
    view: PreviewView,
    inspect: Option<Connection>,
    remote: Option<Arc<RemoteCards>>,
    revision: u64,
}

#[derive(Default)]
pub(super) struct Samples {
    live: Option<Shown>,
    checks: Option<std::collections::BTreeSet<String>>,
    remote: Option<Arc<RemoteCards>>,
    peer: u64,
    sent: RemoteCards,
    watching: Option<Watching>,
    flowing: Arc<HashSet<Endpoint>>,
    lost: bool,
    actions: Arc<Mutex<Actions>>,
}

#[derive(Default)]
struct Actions {
    screens: HashMap<u64, Screen>,
    released: Vec<u64>,
    until_sweep: usize,
}

struct Screen {
    node: String,
    displays: Vec<Weak<RawValue>>,
}

#[derive(Deserialize)]
struct Report {
    cards: Option<Painted>,
    selected: Option<Vec<String>>,
    more: Vec<String>,
    errors: BTreeMap<String, String>,
    channels: BTreeMap<String, String>,
    sample: Option<String>,
    flowing: Option<Vec<String>>,
    late: bool,
    touch: u64,
    behind: HashMap<String, u64>,
    left: HashSet<String>,
}

impl Samples {
    pub fn restart(&mut self) {
        self.lost = true;
        self.live = None;
        self.watching = None;
        self.actions = Arc::default();
        self.sent = RemoteCards::default();
        self.flowing = Arc::default();
    }

    pub fn forget(&mut self, plan: &Plan, before: Option<&Plan>) {
        let mut actions = self.actions.lock().unwrap();
        if !actions.screens.is_empty() {
            let current = plan.kinds();
            let previous = before.map(Plan::kinds).unwrap_or_default();
            let stays = |id: &str| current.contains_key(id) && current.get(id) == previous.get(id);
            actions.screens.retain(|_, screen| stays(&screen.node));
            actions.until_sweep = 0;
        }
        match before {
            Some(before) => {
                self.sent.keep(plan, before);
                if let Some(shown) = &mut self.live {
                    plan.keep(&mut shown.displays, before);
                }
            }
            None => self.lost = true,
        }
    }

    fn released(&self) -> Vec<u64> {
        let mut actions = self.actions.lock().unwrap();
        let mut released = std::mem::take(&mut actions.released);
        if actions.until_sweep == 0 {
            actions.screens.retain(|key, screen| {
                screen.displays.retain(|display| display.strong_count() > 0);
                if screen.displays.is_empty() {
                    released.push(*key);
                }
                !screen.displays.is_empty()
            });
            actions.until_sweep = actions.screens.len();
        }
        released
    }

    fn accept(&mut self, report: &mut Report) {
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
    pub fn offered(&self, name: &str) -> Option<Arc<RawValue>> {
        let hand = name.strip_prefix("$gemma.hand ")?;
        let key = hand.rsplit_once(' ')?.1.parse::<u64>().ok()?;
        let actions = self.samples.actions.lock().unwrap();
        let screen = actions.screens.get(&key)?;
        screen.displays.iter().find_map(Weak::upgrade)
    }

    pub fn landed(&mut self) -> Result<Option<Snapshot>, String> {
        if self.samples.lost || self.samples.live.is_none() {
            return Ok(None);
        }
        self.samples.lost = true;
        let released = self.samples.released();
        let response = self.request(&json!(["landed", released]))?;
        let (mut report, blocks): (Report, _) = decode(response)?;
        let ids = report.selected.take().unwrap_or_default();
        let painted = report.cards.take().ok_or("Missing card drawings")?;
        let Some(shown) = &mut self.samples.live else {
            return Ok(None);
        };
        let direct = shown.finish(painted, blocks, &self.samples.actions, &ids, false)?;
        self.samples.lost = false;
        Ok((!ids.is_empty()).then(|| Snapshot {
            direct,
            revision: 0,
            parent: None,
            remote: None,
            flowing: Arc::default(),
            later: HashSet::new(),
            report,
        }))
    }

    pub fn page(
        &mut self,
        ids: &[String],
        room: Option<Duration>,
        begins: bool,
    ) -> Result<Option<(PreviewFrame, Vec<String>)>, String> {
        if self.samples.lost || self.samples.live.is_none() {
            return Ok(None);
        }
        self.samples.lost = true;
        let room = room.map(|room| room.as_secs_f64() * 1000.);
        let response = self.request(&json!(["page", ids, room, begins]))?;
        let (mut report, blocks): (Report, _) = decode(response)?;
        let drawn = report.selected.take().unwrap_or_default();
        let left = std::mem::take(&mut report.more);
        let painted = report.cards.take().ok_or("Missing card drawings")?;
        let Some(shown) = &mut self.samples.live else {
            return Err("The engine started again".into());
        };
        for id in &painted.hidden {
            self.samples.sent.rows.remove(id);
        }
        let direct = shown.finish(painted, blocks, &self.samples.actions, &drawn, false)?;
        self.samples.lost = false;
        let remote = self.samples.remote.as_ref();
        let page = Snapshot {
            direct,
            revision: 0,
            parent: None,
            remote: remote.map(|cards| cards.sheet(&drawn)),
            flowing: Arc::default(),
            later: HashSet::new(),
            report,
        };
        Ok(Some((page.frame()?, left)))
    }

    pub fn snapshot(
        &mut self,
        visible: Arc<[String]>,
        inspect: Option<&Connection>,
        layout: bool,
        whole: bool,
        request: &(PreviewView, PreviewTicket),
    ) -> Result<Snapshot, String> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let revision = NEXT.fetch_add(1, Ordering::Relaxed);
        let (view, _) = request;
        let direct = json!({
            "pixels": self.samples.checks.as_ref().map(|_| (RemoteCards::LIMIT - 2 * RemoteCards::BUDGET) / 4),
            "density": view.density, "rate": view.rate, "motion": view.motion, "windows": view.windows,
            "held": view.held, "popup": view.popup, "faces": view.faces, "touch": view.touch, "peer":self.samples.peer,
        });
        let fresh = std::mem::replace(&mut self.samples.lost, true);
        let mut later = std::mem::take(&mut self.later);
        later.retain(|id| {
            !fresh
                && self
                    .samples
                    .live
                    .as_ref()
                    .is_some_and(|shown| shown.displays.contains_key(id))
        });
        let watching = self.samples.watching.take();
        let follow = (!whole).then_some(request);
        let prior = follow.zip(watching.as_ref()).filter(|((_, ticket), old)| {
            !fresh
                && old.revision == ticket.revision
                && old.starts == self.starts
                && old.resets == self.resets
        });
        let local = !whole && self.samples.remote.is_none();
        let delta = local
            && prior.is_some_and(|((view, _), old)| {
                old.remote.is_none() && old.view.motion == view.motion
            });
        let prior = prior.filter(|((view, _), old)| {
            !layout
                && !old.layout
                && old.view.density == view.density
                && old.view.rate == view.rate
                && old.view.motion == view.motion
                && old.view.windows == view.windows
                && old.view.groups == view.groups
                && old.visible == visible
                && old.inspect.as_ref() == inspect
        });
        let again = prior.map(|((view, ticket), old)| {
            let mut ids: Vec<_> = ticket.again.iter().map(String::as_str).collect();
            let remote = self.samples.remote.as_ref();
            if let Some(cards) = remote {
                for (id, row) in &cards.rows {
                    let prior = old.remote.as_ref().and_then(|last| last.rows.get(id));
                    if prior.is_none_or(|last| !Arc::ptr_eq(last, row)) {
                        ids.push(id);
                    }
                }
            }
            if let Some(last) = &old.remote {
                for id in last.rows.keys() {
                    if remote.is_none_or(|cards| !cards.rows.contains_key(id)) {
                        ids.push(id);
                    }
                }
            }
            let before = &old.view;
            if view.held != before.held {
                ids.extend(before.held.as_deref());
                ids.extend(view.held.as_deref());
            }
            if view.popup != before.popup {
                for popup in [&before.popup, &view.popup] {
                    ids.extend(popup.get("node").and_then(Value::as_str));
                }
            }
            if !Arc::ptr_eq(&before.faces, &view.faces) {
                for faces in [&before.faces, &view.faces] {
                    for id in faces.as_object().into_iter().flat_map(|map| map.keys()) {
                        if before.faces.get(id) != view.faces.get(id) {
                            ids.push(id);
                        }
                    }
                }
            }
            ids
        });
        let starts = self.starts;
        let released = self.samples.released();
        let channels = std::mem::take(&mut self.channels);
        let members = (!layout && prior.is_none() && !view.groups.is_empty()).then(|| {
            view.groups
                .iter()
                .flat_map(|group| &group.members)
                .collect::<Vec<_>>()
        });
        let response = self.request(&json!(["snapshot", {
            "view": direct, "checks":self.samples.checks, "members":members,
            "channels": channels,
            "released": released,
            "visible": prior.is_none().then_some(&visible), "later": later, "again": again, "inspect": inspect, "layout": layout,
            "fresh": fresh, "whole": whole,
        }]))?;
        if starts > 0 && self.starts != starts {
            self.channels = channels;
            return self.snapshot(visible, inspect, layout, whole, request);
        }
        let (mut report, blocks): (Report, _) = decode(response)?;
        if fresh {
            self.samples.live = None;
            self.samples.sent = RemoteCards::default();
        }
        let parent =
            (delta || prior.is_some() && report.selected.is_some()).then_some(request.1.revision);
        let selected = report.selected.take();
        let ids = selected.as_deref().unwrap_or(&visible);
        let more = std::mem::take(&mut report.more);
        let ids: Vec<_> = ids.iter().cloned().chain(more).collect();
        let painted = report.cards.take().ok_or("Missing card drawings")?;
        self.samples.accept(&mut report);
        let shown = self.samples.live.get_or_insert_with(Shown::default);
        for id in &painted.hidden {
            self.samples.sent.rows.remove(id);
        }
        if !delta {
            shown.delivered.clear();
        } else if !layout
            && let Some(old) = &watching
            && !old.layout
            && old.visible != visible
        {
            let kept: HashSet<_> = visible.iter().collect();
            for id in old.visible.iter().filter(|id| !kept.contains(*id)) {
                shown.delivered.remove(id);
            }
        }
        let direct = shown.finish(painted, blocks, &self.samples.actions, &ids, local)?;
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
        let remote = remote.map(|cards| cards.sheet(&visible));
        self.samples.lost = false;
        if let Some((view, _)) = follow {
            self.samples.watching = Some(Watching {
                layout,
                starts: self.starts,
                resets: self.resets,
                visible,
                inspect: inspect.cloned(),
                remote: self.samples.remote.clone(),
                view: view.clone(),
                revision,
            });
        }
        Ok(Snapshot {
            direct,
            revision,
            parent,
            remote,
            flowing: if layout { Arc::default() } else { flowing },
            later,
            report,
        })
    }
}

pub(crate) struct Snapshot {
    direct: Sheet,
    remote: Option<Sheet>,
    revision: u64,
    parent: Option<u64>,
    flowing: Arc<HashSet<Endpoint>>,
    later: HashSet<String>,
    report: Report,
}

impl Bun {
    pub fn compare_ui(
        &mut self,
        visible: Arc<[String]>,
        source: &str,
    ) -> Result<(PreviewFrame, PreviewFrame), String> {
        let draw = |bun: &mut Self| {
            bun.samples.lost = true;
            let frame = bun.snapshot(visible.clone(), None, true, true, &Default::default())?;
            frame.frame()
        };
        let remote = self.samples.remote.take();
        let current = self.ui.clone();
        let result = (|| {
            let old = draw(self)?;
            self.install_ui(source)?;
            Ok((old, draw(self)?))
        })();
        self.samples.remote = remote;
        self.samples.lost = true;
        self.install_ui(&current)?;
        result
    }
}

impl Snapshot {
    fn frame(&self) -> Result<PreviewFrame, String> {
        let mut sheets = vec![self.direct.clone()];
        if let Some(remote) = &self.remote {
            sheets.push(remote.clone());
        }
        let mut displays = BTreeMap::new();
        for sheet in &mut sheets {
            displays.append(&mut sheet.displays);
        }
        let any = |part: fn(&Sheet) -> bool| sheets.iter().any(part);
        let late = any(|sheet| sheet.waits);
        let late = self.report.late || late;
        Ok(PreviewFrame {
            hidden: self.direct.hidden.clone(),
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
            touch: self.report.touch,
            behind: self.report.behind.clone(),
            left: self.report.left.clone(),
            basis: Basis {
                revision: self.revision,
                parent: self.parent,
                again: Some(
                    sheets
                        .iter_mut()
                        .flat_map(|sheet| sheet.again.drain(..))
                        .chain(self.later.iter().cloned())
                        .collect(),
                ),
            },
        })
    }
}

#[derive(Clone)]
pub struct Numbered<T>(Vec<Arc<HashMap<u64, T>>>);

impl<T> Default for Numbered<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> From<HashMap<u64, T>> for Numbered<T> {
    fn from(all: HashMap<u64, T>) -> Self {
        Self(vec![Arc::new(all)])
    }
}

impl<T> Numbered<T> {
    pub fn get(&self, number: &u64) -> Option<&T> {
        self.0.iter().find_map(|part| part.get(number))
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u64, &T)> {
        self.0.iter().flat_map(|part| part.iter())
    }
}

impl<T: Clone> Numbered<T> {
    fn join(&mut self, next: &Self) {
        let mut all = std::mem::take(&mut self.0).into_iter();
        let mut one = all.next().unwrap_or_default();
        let rest = all.as_slice().iter().chain(&next.0);
        let rest = rest.flat_map(|part| part.iter());
        Arc::make_mut(&mut one).extend(rest.map(|(number, part)| (*number, part.clone())));
        self.0 = vec![one];
    }
}

impl<T> Index<&u64> for Numbered<T> {
    type Output = T;

    fn index(&self, number: &u64) -> &T {
        self.get(number).expect("a numbered part")
    }
}

pub struct PreviewFrame {
    pub hidden: Vec<String>,
    pub flowing: Arc<HashSet<Endpoint>>,
    pub displays: BTreeMap<String, Arc<RawValue>>,
    pub parts: Numbered<Arc<RawValue>>,
    pub prints: Numbered<Arc<Vec<u8>>>,
    pub channels: BTreeMap<String, String>,
    pub sample: Option<String>,
    pub errors: BTreeMap<String, String>,
    pub looked: HashMap<String, bool>,
    pub touch: u64,
    pub behind: HashMap<String, u64>,
    pub left: HashSet<String>,
    pub animate: bool,
    pub late: bool,
    pub transitioning: bool,
    pub settling: bool,
    pub shows_clock: bool,
    pub basis: Basis,
}

impl PreviewFrame {
    pub fn join(&mut self, mut next: Self) {
        self.displays.append(&mut next.displays);
        self.parts.join(&next.parts);
        self.prints.join(&next.prints);
    }
}

#[derive(Clone, Default)]
pub struct Basis {
    again: Option<Arc<[String]>>,
    revision: u64,
    parent: Option<u64>,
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

    pub fn again(&self, id: &str) -> bool {
        let again = self.again.as_deref().unwrap_or_default();
        again.iter().any(|waiting| waiting == id)
    }

    pub fn defer(&mut self) {
        self.again = None;
    }

    pub fn accepts(&self, newer: &Self) -> bool {
        newer.again.is_none()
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
        if newer.again.is_some() {
            *self = newer;
        }
        true
    }
}

#[derive(Default)]
struct Shown {
    delivered: HashSet<String>,
    displays: HashMap<String, Arc<RawValue>>,
    parts: Arc<HashMap<u64, Arc<RawValue>>>,
    prints: Arc<HashMap<u64, Arc<Vec<u8>>>>,
}

#[derive(Deserialize)]
struct Painted {
    again: Vec<String>,
    hands: Vec<(String, u64, f64)>,
    #[serde(default)]
    used: HashMap<String, Vec<u64>>,
    displays: HashMap<String, Arc<RawValue>>,
    parts: Vec<(u64, Arc<RawValue>)>,
    prints: Vec<u64>,
    dropped: Vec<u64>,
    hidden: Vec<String>,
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
    pub held: Option<String>,
    pub popup: Value,
    pub faces: Arc<Value>,
}

#[derive(Clone, Default)]
struct Sheet {
    hidden: Vec<String>,
    used: HashMap<String, Vec<u64>>,
    again: Vec<String>,
    displays: BTreeMap<String, Arc<RawValue>>,
    parts: Arc<HashMap<u64, Arc<RawValue>>>,
    prints: Arc<HashMap<u64, Arc<Vec<u8>>>>,
    looked: HashMap<String, bool>,
    waits: bool,
    animate: bool,
    transitioning: bool,
    settling: bool,
    shows_clock: bool,
}

impl Shown {
    fn update(&mut self, painted: &mut Painted, blocks: Vec<Vec<u8>>) -> Result<(), String> {
        for id in painted.hidden.iter().chain(painted.displays.keys()) {
            self.delivered.remove(id);
        }
        for id in &painted.hidden {
            self.displays.remove(id);
        }
        self.displays.extend(painted.displays.drain());
        if !painted.parts.is_empty() || !painted.dropped.is_empty() {
            let parts = Arc::make_mut(&mut self.parts);
            parts.extend(painted.parts.drain(..));
            for number in &painted.dropped {
                parts.remove(number);
            }
        }
        if !painted.prints.is_empty() || !painted.dropped.is_empty() {
            let prints = Arc::make_mut(&mut self.prints);
            let mut blocks = blocks.into_iter().map(Arc::new);
            for part in painted.prints.drain(..) {
                prints.insert(
                    part,
                    blocks.next().ok_or("A picture of the display is missing")?,
                );
            }
            for number in &painted.dropped {
                prints.remove(number);
            }
        }
        Ok(())
    }

    fn finish(
        &mut self,
        mut painted: Painted,
        blocks: Vec<Vec<u8>>,
        actions: &Mutex<Actions>,
        ids: &[String],
        track: bool,
    ) -> Result<Sheet, String> {
        if !painted.hands.is_empty() || !painted.hidden.is_empty() {
            let mut actions = actions.lock().unwrap();
            for (id, key, _) in painted.hands.drain(..) {
                if let Some(display) = painted.displays.get(&id) {
                    let screen = actions.screens.entry(key).or_insert_with(|| Screen {
                        node: id,
                        displays: Vec::new(),
                    });
                    screen.displays.push(Arc::downgrade(display));
                }
            }
            actions.until_sweep = 0;
        }
        let looked = ids
            .iter()
            .map(|id| (id.clone(), painted.displays.contains_key(id)))
            .collect();
        self.update(&mut painted, blocks)?;
        let displays: BTreeMap<_, _> = ids
            .iter()
            .filter(|id| !track || !self.delivered.contains(*id))
            .filter_map(|id| Some((id.clone(), self.displays.get(id)?.clone())))
            .collect();
        if track {
            self.delivered.extend(displays.keys().cloned());
        }
        Ok(Sheet {
            hidden: painted.hidden,
            used: painted.used,
            again: painted.again,
            displays,
            parts: self.parts.clone(),
            prints: self.prints.clone(),
            looked,
            waits: painted.waits,
            animate: painted.animate,
            transitioning: painted.transitioning,
            settling: painted.settling,
            shows_clock: painted.awake,
        })
    }
}

impl Presenter {
    pub(crate) fn render(&mut self, snapshot: &Snapshot) -> Result<PreviewFrame, String> {
        snapshot.frame()
    }
}
