use crate::{
    Code, Endpoint, Engine, Error, Graph, GraphError, Interface, Interfaces, Interrupt, Kit,
    LiveGraph, Presenter, Shape, Zone, editor,
    editor::{Held, PanelView, Parts},
    words, wrapped,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json, value::RawValue};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    sync::Arc,
    time::Duration,
};

struct Stage {
    live: LiveGraph,
    graph: Graph,
    specs: Interfaces,
    panel: Option<PanelView>,
    layers: BTreeMap<String, Value>,
    presenter: Presenter,
    shown: BTreeMap<String, Arc<RawValue>>,
    sent: HashSet<u32>,
    parts: Parts,
    prints: Arc<HashMap<u32, Arc<Vec<u8>>>>,
}

#[derive(Default)]
struct Page {
    stages: BTreeMap<u32, Stage>,
    opened: u32,
    held: BTreeMap<i64, Held>,
    answer: Vec<u8>,
}

thread_local! {
    static PAGE: RefCell<Page> = RefCell::default();
}

type Answer = Result<Value, String>;

fn said(error: Error) -> String {
    match error {
        Error::Definition { message, .. }
        | Error::Execution(message)
        | Error::Resolve { message, .. } => message,
        other => other.to_string(),
    }
}

fn read<T: DeserializeOwned>(given: &[Value], at: usize) -> Result<T, String> {
    let value = given.get(at).cloned().unwrap_or_default();
    serde_json::from_value(value).map_err(|error| error.to_string())
}

fn told(live: &LiveGraph, graph: &Graph, error: &GraphError) -> String {
    let name = |id: &str| {
        let node = graph.nodes.iter().find(|node| node.id == id);
        let name = node.and_then(|node| live.name(&node.kind)).unwrap_or(id);
        let spec = live.interfaces().get(id);
        spec.map_or(name, |spec| spec.title(name)).to_owned()
    };
    match error {
        GraphError::Mismatch {
            to,
            actual,
            expected,
            ..
        } => {
            let spec = live.interfaces().get(&to.node);
            let port = spec.map_or_else(|| to.port.clone(), |spec| spec.name(true, &to.port));
            words::refusal(&name(&to.node), &port, expected, actual)
        }
        GraphError::Complaint { to, message, .. } => format!("{}: {message}", name(&to.node)),
        other => other.to_string(),
    }
}

impl Stage {
    fn install(&mut self, graph: &Graph) -> Answer {
        self.live.update(graph).map_err(said)?;
        let routes = graph.routes().map_err(|error| error.to_string())?;
        let specs = graph.interfaces(&routes, self.live.interfaces());
        let wrong = specs.iter().map(|(id, spec)| {
            let wrong = spec.misfits.iter();
            let wrong = wrong.map(|(port, error)| (port.clone(), told(&self.live, graph, error)));
            (id.clone(), wrong.collect::<BTreeMap<_, _>>())
        });
        let wrong: BTreeMap<_, _> = wrong.filter(|(_, wrong)| !wrong.is_empty()).collect();
        let signs = editor::signs(graph, &routes, &specs);
        self.layers.retain(|id, _| specs.contains_key(id));
        self.specs = specs;
        self.graph = graph.clone();
        Ok(json!({"interfaces": self.specs, "wrong": wrong, "signs": signs}))
    }

    fn ask_faces(&mut self) -> bool {
        let mut asks = self.panel.as_ref().map_or(Value::Null, PanelView::asks);
        for (id, layers) in &self.layers {
            asks[id]["layers"] = layers.clone();
        }
        if *self.presenter.faces == asks {
            return false;
        }
        self.presenter.faces = Arc::new(asks);
        true
    }

    fn frame(&mut self, ids: &[String], whole: bool) -> Answer {
        if whole {
            self.shown.clear();
            self.sent.clear();
            self.prints = Arc::default();
        }
        let draw = self.live.prepare_frame(ids, None, false);
        let frame = draw(&mut self.presenter).map_err(said)?;
        let shown = &mut self.shown;
        let fresh = frame.displays.into_iter().filter(|(id, display)| {
            let old = shown.insert(id.clone(), display.clone());
            old.is_none_or(|old| !Arc::ptr_eq(&old, display))
        });
        let fresh: BTreeMap<_, _> = fresh.collect();
        let parts = frame
            .parts
            .iter()
            .filter_map(|(&id, part)| self.sent.insert(id).then_some((id, Some(part))));
        let mut parts: BTreeMap<_, _> = parts.collect();
        for id in self.sent.extract_if(|id| !frame.parts.contains_key(id)) {
            parts.insert(id, None);
        }
        let prints = frame.prints.keys();
        let prints = prints.filter(|print| !self.prints.contains_key(print));
        let prints: Vec<_> = prints.copied().collect();
        let answer = json!({
            "displays": fresh, "parts": parts, "prints": prints, "errors": frame.errors,
            "flowing": frame.flowing.iter().map(|end| (&end.node, &end.port)).collect::<Vec<_>>(),
            "animate": frame.animate, "transitioning": frame.transitioning, "late": frame.late,
        });
        self.parts = frame.parts;
        self.prints = frame.prints;
        Ok(answer)
    }
}

#[derive(Deserialize)]
struct Pair {
    given: Shape,
    wanted: Shape,
    taker: String,
    port: String,
}

impl Page {
    fn stage(&mut self, given: &[Value]) -> Result<&mut Stage, String> {
        let id: u32 = read(given, 1)?;
        self.stages
            .get_mut(&id)
            .ok_or_else(|| "no such stage".into())
    }

    fn open(&mut self, prelude: &str, kinds: Vec<(String, String)>) -> Answer {
        let engine = Engine::in_project(Path::new("."), prelude, None);
        let mut engine = engine.map_err(said)?;
        let mut wrong = BTreeMap::new();
        for (kind, source) in kinds {
            if let Err(error) = engine.register_at(&kind, &source, None) {
                wrong.insert(kind, said(error));
            }
        }
        let stage = Stage {
            live: engine.live(&Graph::default()).map_err(said)?,
            graph: Graph::default(),
            specs: Interfaces::default(),
            panel: None,
            layers: BTreeMap::new(),
            presenter: Presenter::default(),
            shown: BTreeMap::new(),
            sent: HashSet::new(),
            parts: Parts::default(),
            prints: Arc::default(),
        };
        self.opened += 1;
        self.stages.insert(self.opened, stage);
        Ok(json!({"stage": self.opened, "wrong": wrong}))
    }

    fn answer(&mut self, given: &[Value]) -> Answer {
        let operation: String = read(given, 0)?;
        match operation.as_str() {
            "kit" => {
                let files: BTreeMap<String, String> = read(given, 1)?;
                let files = files
                    .into_iter()
                    .map(|(path, text)| (path.into(), text.into()));
                let kit = Kit::of(&files.collect::<Code>())?;
                let plain = kit.ui();
                Ok(json!({"ui": wrapped(&plain), "plain": plain, "prelude": kit.prelude}))
            }
            "open" => self.open(&read::<String>(given, 1)?, read(given, 2)?),
            "close" => {
                self.stages.remove(&read(given, 1)?);
                Ok(Value::Null)
            }
            "shots" => {
                crate::States::read(&read::<String>(given, 1)?)?;
                Ok(Value::Null)
            }
            "sheet" => {
                let form = match given.get(2).and_then(Value::as_str) {
                    Some("setup") => crate::Form::Setup,
                    Some("demo") => crate::Form::Demo,
                    _ => crate::Form::Project,
                };
                crate::sheet::open(&read::<String>(given, 1)?, form)
            }
            "write" => Ok(Value::String(
                read::<crate::sheet::Edits>(given, 1)?.apply()?.text(),
            )),
            "graph" => {
                let sheet = read::<crate::sheet::Edits>(given, 2)?.apply()?;
                self.stage(given)?.install(&sheet.graph)
            }
            mode @ ("advance" | "live" | "step") => {
                let (to, limit): (f64, usize) = (read(given, 2)?, read(given, 3)?);
                let live = &mut self.stage(given)?.live;
                let went = match mode {
                    "step" => live.try_step(),
                    "live" => live.play_to(Duration::from_secs_f64(to)),
                    _ => live.advance_to(Duration::from_secs_f64(to), limit),
                };
                let went = went.map_err(said)?;
                Ok(json!({
                    "reached": went.reached, "time": went.time, "tick": went.tick,
                    "next": went.next, "steps": went.steps, "running": went.running, "pending": went.pending,
                }))
            }
            "frame" => {
                let ids: Vec<_> = read(given, 2)?;
                let whole = read::<Option<bool>>(given, 3)?.unwrap_or(false);
                self.stage(given)?.frame(&ids, whole)
            }
            "act" => {
                let (node, name): (String, String) = (read(given, 2)?, read(given, 3)?);
                let event = given.get(4).cloned().unwrap_or_default();
                let live = &mut self.stage(given)?.live;
                let deed = live.ui_action(&node, &name, &event).map_err(said)?;
                Ok(json!(deed.values))
            }
            "card" => {
                let (id, title): (String, String) = (read(given, 2)?, read(given, 3)?);
                let stage = self.stage(given)?;
                let spec = stage.specs.get(&id).ok_or("no such node")?;
                let display = stage.shown.get(&id).map_or("{}", |display| display.get());
                let mut card = editor::card(spec, display, &stage.parts, &title)?;
                if let Some(layers) = card.as_object_mut().and_then(|card| card.remove("layers")) {
                    stage.layers.insert(id, layers);
                } else {
                    stage.layers.remove(&id);
                }
                Ok(card)
            }
            "settle" => Ok(json!(self.stage(given)?.ask_faces())),
            "panel" => {
                let (panel, across): (Option<Vec<Zone>>, _) = (read(given, 2)?, read(given, 3)?);
                let stage = self.stage(given)?;
                let panel = panel.map(|panel| PanelView::of(panel, across, &stage.graph));
                stage.panel = panel.transpose()?;
                stage.ask_faces();
                Ok(Value::Null)
            }
            "windows" => {
                self.stage(given)?.presenter.windows = read(given, 2)?;
                Ok(Value::Null)
            }
            "pieces" => {
                let titles = read(given, 2)?;
                let stage = self.stage(given)?;
                let Some(panel) = &stage.panel else {
                    return Ok(Value::Null);
                };
                let displays = panel.seen().filter_map(|id| {
                    let display = stage.shown.get(id)?;
                    Some((id.clone(), display.get()))
                });
                panel.told(
                    &stage.graph,
                    &stage.specs,
                    titles,
                    displays.collect(),
                    &stage.parts,
                )
            }
            "lead" => Ok(editor::lead(&read(given, 1)?)),
            "terminals" => {
                let (spec, title): (Interface, String) = (read(given, 1)?, read(given, 2)?);
                Ok(editor::terminals(&spec, &title, read(given, 3)?))
            }
            "fittings" => Ok(editor::fittings()),
            "hold" => {
                let held = Held::new(read(given, 2)?)?;
                self.held.insert(read(given, 1)?, held);
                Ok(Value::Null)
            }
            "pull" => {
                let held = self.held.get_mut(&read(given, 1)?);
                let held = held.ok_or("nothing is held")?;
                Ok(held.to(read(given, 2)?, read(given, 3)?))
            }
            "drop" => {
                let held = self.held.remove(&read(given, 1)?);
                let held = held.ok_or("nothing is held")?;
                Ok(held.end(read(given, 2)?, read(given, 3)?, read(given, 4)?))
            }
            "values" => {
                let ids: Vec<String> = read(given, 2)?;
                let live = &mut self.stage(given)?.live;
                live.refresh(&ids).map_err(said)?;
                Ok(json!({"values": live.results(), "errors": live.errors()}))
            }
            "reset" => {
                let stage = self.stage(given)?;
                stage.live.reset().map_err(said)?;
                Ok(Value::Null)
            }
            "fit" => {
                let pair: Pair = read(given, 1)?;
                let (wanted, given) = (&pair.wanted, &pair.given);
                let fits = wanted.takes(given);
                let how = fits.then(|| match wanted.turned(given) {
                    _ if wanted.accepts(given) => json!("whole"),
                    _ if wanted.wraps(given) => json!("list"),
                    Some((turn, _)) => json!(turn),
                    None => json!("each"),
                });
                let why = || words::refusal(&pair.taker, &pair.port, &pair.wanted, &pair.given);
                Ok(json!({
                    "fits": fits, "how": how, "sure": wanted.sure_of(given),
                    "why": (!fits).then(why),
                }))
            }
            "word" => {
                let shape: Shape = read(given, 1)?;
                Ok(json!(words::kind(&shape)))
            }
            other => Err(format!("unknown operation {other}")),
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn room(size: usize) -> *mut u8 {
    let mut bytes = Vec::with_capacity(size);
    let place = bytes.as_mut_ptr();
    std::mem::forget(bytes);
    place
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ask(place: *mut u8, size: usize) -> *const u8 {
    let bytes = unsafe { Vec::from_raw_parts(place, size, size) };
    let given: Result<Vec<Value>, _> = serde_json::from_slice(&bytes);
    PAGE.with_borrow_mut(|page| {
        let answer = given.map_err(|error| error.to_string());
        let answer = answer.and_then(|given| page.answer(&given));
        let answer = match answer {
            Ok(value) => json!([true, value]),
            Err(error) => json!([false, error]),
        };
        page.answer = answer.to_string().into_bytes();
        page.answer.as_ptr()
    })
}

#[unsafe(no_mangle)]
extern "C" fn answered() -> usize {
    PAGE.with_borrow(|page| page.answer.len())
}

#[unsafe(no_mangle)]
extern "C" fn print(stage: u32, print: u32) -> *const u8 {
    PAGE.with_borrow_mut(|page| {
        let print = page
            .stages
            .get(&stage)
            .and_then(|stage| stage.prints.get(&print));
        page.answer = print.map(|print| print.to_vec()).unwrap_or_default();
        page.answer.as_ptr()
    })
}
