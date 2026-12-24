use super::{Bun, Disabled, Interrupt, Plan, Response, Scripts};
use crate::Endpoint;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};

struct Row {
    values: Box<RawValue>,
    media: Vec<(u64, Arc<Medium>)>,
    plain: bool,
}

struct Medium {
    number: u64,
    data: Box<RawValue>,
    blocks: Vec<Arc<Vec<u8>>>,
    picture: bool,
}

#[derive(Default)]
pub(super) struct Samples {
    rows: HashMap<String, Arc<Row>>,
    flowing: Arc<HashSet<Endpoint>>,
    media: u64,
    lost: bool,
}

#[derive(Deserialize)]
struct Report {
    rows: Vec<(String, Box<RawValue>, Vec<u64>, bool)>,
    media: Vec<(u64, Box<RawValue>)>,
    blocks: Vec<(usize, bool)>,
    tick: Box<RawValue>,
    errors: BTreeMap<String, String>,
    sample: Option<String>,
    flowing: Option<Vec<String>>,
    late: bool,
}

impl Samples {
    pub fn forget(&mut self, plan: &Plan) {
        plan.keep(&mut self.rows);
    }

    fn accept(&mut self, report: &mut Report, blocks: Vec<Vec<u8>>) {
        let mut known: HashMap<_, _> = self
            .rows
            .values()
            .flat_map(|row| row.media.iter().cloned())
            .collect();
        let mut blocks = blocks.into_iter().map(Arc::new);
        for ((number, data), (count, picture)) in
            report.media.drain(..).zip(report.blocks.drain(..))
        {
            self.media += 1;
            let medium = Medium {
                number: self.media,
                data,
                blocks: blocks.by_ref().take(count).collect(),
                picture,
            };
            known.insert(number, Arc::new(medium));
        }
        for (id, values, media, plain) in report.rows.drain(..) {
            let media = media
                .into_iter()
                .filter_map(|number| Some((number, known.get(&number)?.clone())))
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
    pub fn snapshot(
        &mut self,
        visible: &[String],
        inspect: Option<&Endpoint>,
        layout: bool,
        playhead: Option<Duration>,
        wait: bool,
    ) -> Result<Snapshot, String> {
        let fresh = std::mem::replace(&mut self.samples.lost, true);
        self.request(&json!(["draw", visible, self.picks, wait]))?;
        let response = self.request(&json!(["snapshot", {
            "visible": visible, "inspect": inspect, "layout": layout, "fresh": fresh, "picks": self.picks,
        }]))?;
        let (mut report, blocks): (Report, _) = decode(response)?;
        if report.blocks.iter().map(|(count, _)| count).sum::<usize>() != blocks.len() {
            return Err("Incomplete media in the display snapshot".into());
        }
        self.samples.accept(&mut report, blocks);
        let rows = visible
            .iter()
            .map(|id| Some((id.clone(), self.samples.rows.get(id)?.clone())))
            .collect::<Option<_>>()
            .ok_or("Incomplete display snapshot")?;
        self.samples.lost = false;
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
            playhead: playhead.map(|t| t.as_secs_f64()),
            rows,
            report,
        })
    }
}

pub(crate) struct Snapshot {
    root: PathBuf,
    scripts: Arc<Scripts>,
    budget: Option<Duration>,
    session: Arc<()>,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Arc<Plan>,
    flowing: Arc<HashSet<Endpoint>>,
    playhead: Option<f64>,
    rows: Vec<(String, Arc<Row>)>,
    report: Report,
}

impl Snapshot {
    pub fn compare_ui(self, source: &str) -> Result<(PreviewFrame, PreviewFrame), String> {
        let mut renderer = Presenter::default();
        let old = renderer.render(&self, true)?;
        let bun = renderer.runtime.as_mut().unwrap();
        bun.install_ui(source)?;
        let new = renderer.paint(&self, true, None)?;
        Ok((old, new))
    }

    fn frame(&self, shown: &Shown) -> Result<PreviewFrame, String> {
        let displays = self
            .rows
            .iter()
            .map(|(id, _)| Some((id.clone(), shown.displays.get(id)?.clone())))
            .collect::<Option<_>>()
            .ok_or("Incomplete display frame")?;
        Ok(PreviewFrame {
            flowing: self.flowing.clone(),
            displays,
            parts: shown.parts.clone(),
            prints: shown.prints.clone(),
            sample: self.report.sample.clone(),
            errors: self.report.errors.clone(),
            animate: false,
            late: self.report.late,
            transitioning: false,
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
                    playhead: self.playhead,
                    tick: self.report.tick.clone(),
                })),
                rows: self.rows.iter().cloned().collect(),
            },
        })
    }
}

pub struct PreviewFrame {
    pub flowing: Arc<HashSet<Endpoint>>,
    pub displays: BTreeMap<String, Arc<RawValue>>,
    pub parts: Arc<HashMap<u32, Arc<RawValue>>>,
    pub prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
    pub sample: Option<String>,
    pub errors: BTreeMap<String, String>,
    pub animate: bool,
    pub late: bool,
    pub transitioning: bool,
    pub shows_clock: bool,
    pub basis: Basis,
}

#[derive(Clone, Default)]
pub struct Basis {
    origin: Option<Arc<Origin>>,
    rows: HashMap<String, Arc<Row>>,
}

struct Origin {
    root: PathBuf,
    scripts: Arc<Scripts>,
    budget: Option<Duration>,
    session: Arc<()>,
    resets: usize,
    setup: Arc<Vec<Arc<Vec<u8>>>>,
    plan: Arc<Plan>,
    playhead: Option<f64>,
    tick: Box<RawValue>,
}

impl Basis {
    pub fn update(&mut self, newer: Self) {
        if let Some(origin) = newer.origin {
            origin.plan.keep(&mut self.rows);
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
            playhead: origin.playhead,
            rows: self.rows.into_iter().collect(),
            report: Report {
                rows: vec![],
                media: vec![],
                blocks: vec![],
                tick: origin.tick.clone(),
                errors: BTreeMap::new(),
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
    rows: HashMap<String, Arc<Row>>,
    displays: HashMap<String, Arc<RawValue>>,
    parts: Arc<HashMap<u32, Arc<RawValue>>>,
    prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
}

type PaintedRow<'a> = (&'a str, &'a RawValue, Vec<(u64, u64)>, bool);

#[derive(Clone, PartialEq, Serialize)]
pub struct NumberEntry {
    pub node: String,
    pub key: String,
    pub path: String,
    pub text: String,
    pub selected: bool,
}

#[derive(Serialize)]
struct Paint<'a> {
    fresh: bool,
    whole: bool,
    tick: &'a RawValue,
    playhead: Option<f64>,
    entry: Option<&'a NumberEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entry_selection: Option<[usize; 2]>,
    motion: bool,
    visible: Vec<&'a str>,
    rows: Vec<PaintedRow<'a>>,
    media: Vec<(u64, &'a RawValue, Option<usize>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ahead: Option<&'a Ahead>,
}

#[derive(Deserialize)]
struct Painted {
    displays: HashMap<String, Arc<RawValue>>,
    parts: Vec<(u32, Arc<RawValue>)>,
    prints: Vec<(u32, Option<u64>)>,
    dropped: Vec<u32>,
    missing: Vec<u64>,
    animate: bool,
    awake: bool,
    transitioning: bool,
}

#[derive(Default)]
pub struct Presenter {
    pub entry: Option<NumberEntry>,
    pub entry_selection: Option<[usize; 2]>,
    pub motion: bool,
    runtime: Option<Bun>,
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
            return snapshot.frame(&Shown::default());
        }
        loop {
            self.prepare(snapshot)?;
            let result = self.paint(snapshot, whole, ahead);
            let interrupt = &self.runtime.as_ref().unwrap().interrupt;
            if !self.disabled.add(interrupt, &snapshot.plan) {
                return result;
            }
        }
    }

    fn prepare(&mut self, snapshot: &Snapshot) -> Result<(), String> {
        let moved = |bun: &Bun| !Arc::ptr_eq(&bun.session, &snapshot.session);
        let reset = |bun: &Bun| moved(bun) || bun.resets != snapshot.resets;
        if self.runtime.as_ref().is_some_and(reset) {
            self.disabled = Disabled::default();
            self.plan = None;
            self.shown = None;
        }
        if self.runtime.as_ref().is_none_or(|bun| {
            moved(bun)
                || bun.setup.len() > snapshot.setup.len()
                || bun.interrupt.0.0.lock().unwrap().broken
        }) {
            let interrupt = Interrupt::default();
            if let Some(budget) = snapshot.budget {
                interrupt.watch(budget);
            }
            self.runtime = Some(Bun {
                root: snapshot.root.clone(),
                scripts: snapshot.scripts.clone(),
                prelude: String::new(),
                ui: String::new(),
                budget: snapshot.budget,
                interrupt,
                pipes: None,
                session: snapshot.session.clone(),
                resets: snapshot.resets,
                setup: snapshot.setup.clone(),
                plan: None,
                samples: Samples::default(),
                picks: Vec::new(),
                disabled: Disabled::default(),
                restarted: false,
                core: String::new(),
            });
            self.plan = None;
            self.shown = None;
        }
        let bun = self.runtime.as_mut().unwrap();
        if bun.pipes.is_none()
            && let Err(error) = bun.spawn()
        {
            bun.stop();
            return Err(error);
        }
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
            self.plan = Some(snapshot.plan.clone());
            if let Some(shown) = &mut self.shown {
                snapshot.plan.keep(&mut shown.rows);
                snapshot.plan.keep(&mut shown.displays);
            }
        }
        Ok(())
    }

    fn paint(
        &mut self,
        snapshot: &Snapshot,
        whole: bool,
        ahead: Option<&Ahead>,
    ) -> Result<PreviewFrame, String> {
        let previous = self.shown.take().filter(|_| !whole);
        let fresh = previous.is_none();
        let mut shown = previous.unwrap_or_default();
        let held: HashSet<_> = shown
            .rows
            .values()
            .flat_map(|row| &row.media)
            .map(|(_, medium)| medium.number)
            .collect();
        let changed: Vec<_> = snapshot
            .rows
            .iter()
            .filter(|(id, row)| shown.rows.get(id).is_none_or(|old| !Arc::ptr_eq(old, row)))
            .collect();
        let report = &snapshot.report;
        let known: BTreeMap<_, _> = snapshot
            .rows
            .iter()
            .flat_map(|(_, row)| &row.media)
            .map(|(_, medium)| (medium.number, medium))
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
            fresh,
            whole,
            tick: &report.tick,
            playhead: snapshot.playhead,
            entry: self.entry.as_ref(),
            entry_selection: self.entry_selection,
            motion: self.motion,
            visible: snapshot.rows.iter().map(|(id, _)| id.as_str()).collect(),
            rows: changed
                .iter()
                .map(|(id, row)| {
                    let media = row.media.iter().map(|(name, m)| (*name, m.number));
                    (id.as_str(), &*row.values, media.collect(), row.plain)
                })
                .collect(),
            media: vec![],
            ahead,
        };
        let bun = self.runtime.as_mut().unwrap();
        let (mut animate, mut transitioning) = (false, false);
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
            animate,
            transitioning,
            shows_clock,
            ..snapshot.frame(&shown)?
        };
        self.shown = (!whole).then_some(shown);
        Ok(frame)
    }
}
