use super::{EDIT_ACTION, Edit, Painter, Replies, Reply, State, Worker};
use crate::editor::{
    display::{Display, Source},
    surface::{Drag, Press},
    windows::Windows,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_millis(33);
const IDLE: Duration = Duration::from_secs(120);

type Displays = BTreeMap<String, Arc<Display>>;
type Step = (Option<String>, Value);

type Waiting = Arc<Mutex<Option<Draw>>>;

enum Request {
    Prepare(gemma::Basis),
    Draw(Waiting),
}

struct Draw {
    number: u64,
    asked: Instant,
    basis: gemma::Basis,
    controls: Arc<Controls>,
    ahead: gemma::Ahead,
    popup: Value,
    faces: Arc<Value>,
}

pub struct Face {
    number: u64,
    asked: Instant,
    pub displays: Option<Displays>,
}

#[derive(Default)]
pub(super) struct Lead {
    sender: Option<mpsc::Sender<Request>>,
    sent: Option<Instant>,
    controls: Option<Arc<Controls>>,
    waiting: Waiting,
    in_flight: Option<u64>,
    pub(super) painted: Option<Instant>,
    next: u64,
    wanted: u64,
    ahead: Displays,
}

struct Controls {
    node: String,
    source: Source,
    ticket: u64,
    names: HashSet<String>,
}

impl Controls {
    fn new(id: &str, display: &Display) -> Self {
        let mut names = HashSet::new();
        hands(display, |name| {
            names.insert(name.to_owned());
        });
        let ticket = names
            .iter()
            .next()
            .and_then(|name| name.rsplit_once(' '))
            .and_then(|(_, ticket)| ticket.parse().ok())
            .unwrap_or_default();
        Self {
            node: id.to_owned(),
            source: display.source.clone(),
            ticket,
            names,
        }
    }
}

impl Lead {
    fn node(&self) -> Option<&str> {
        self.controls
            .as_ref()
            .map(|controls| controls.node.as_str())
    }

    pub(super) fn leave(&mut self) {
        if self.controls.take().is_some() {
            self.waiting.lock().unwrap().take();
            self.waiting = Waiting::default();
        }
        self.in_flight = None;
        self.wanted = self.next;
    }

    pub(super) fn end(&mut self, displays: &mut Displays) {
        self.leave();
        displays.append(&mut self.ahead);
    }

    fn shown(&self) -> bool {
        self.node().is_some_and(|id| self.ahead.contains_key(id))
    }

    pub(super) fn reload(&mut self, displays: &mut Displays) {
        self.end(displays);
        self.sender = None;
        self.sent = None;
    }

    fn push(steps: &mut Vec<Step>, step: Step) {
        let same = |(old, before): &Step, (new, now): &Step| {
            old == new
                && match new.as_deref() {
                    None => before
                        .as_object()
                        .zip(now.as_object())
                        .is_some_and(|(a, b)| a.keys().eq(b.keys())),
                    Some(_) => moves(before) && moves(now),
                }
        };
        match steps.last_mut() {
            Some(last) if same(last, &step) => *last = step,
            _ => steps.push(step),
        }
    }
}

pub(super) fn moves(event: &Value) -> bool {
    event["gesture"] == "drag" && event["begin"] == false && event["held"] != false
}

fn starts(name: &str, event: &Value) -> bool {
    event["begin"] == true && (event["gesture"] == "drag" || name == EDIT_ACTION)
}

impl Worker {
    pub(super) fn lead_action(&mut self, id: &str, name: &str, event: &Value) {
        if name.starts_with("$gemma.hand ") && event["gesture"] != "drag" {
            return;
        }
        let step = (Some(name.to_owned()), event.clone());
        self.lead(id, starts(name, event), step);
    }

    pub(super) fn lead_settings(&mut self, id: &str, values: &gemma::Values, drag: bool) {
        self.lead(id, drag, (None, json!(values)));
    }

    fn lead(&mut self, id: &str, start: bool, step: Step) {
        if self.stopped() {
            return;
        }
        let leads = self.lead.node() == Some(id);
        let begin = start && self.confirmed(id);
        if begin {
            if !leads
                && !self.unfinished.contains_key(id)
                && self.refresh.cost.max(self.lag) < PATIENCE
            {
                self.lead.leave();
                return;
            }
            self.lead.leave();
            let Some(display) = self
                .lead
                .ahead
                .get(id)
                .or_else(|| self.previews.displays.get(id))
            else {
                return;
            };
            self.lead.controls = Some(Arc::new(Controls::new(id, display)));
        } else if !leads {
            return;
        }
        let number = self.lead.next;
        self.lead.next += 1;
        self.lead.in_flight = Some(number);
        let asked = Instant::now();
        let mut waiting = self.lead.waiting.lock().unwrap();
        if let Some(draw) = waiting.as_mut() {
            draw.asked = asked;
            draw.number = number;
            Lead::push(&mut draw.ahead.steps, step);
            return;
        }
        let Some(basis) = self.previews.basis.only(id) else {
            drop(waiting);
            return self.lead.leave();
        };
        *waiting = Some(Draw {
            number,
            asked,
            basis,
            controls: self.lead.controls.clone().unwrap(),
            ahead: gemma::Ahead {
                begin,
                steps: vec![step],
            },
            popup: json!(self.popup),
            faces: self.faces.clone(),
        });
        drop(waiting);
        self.send_ahead(Request::Draw(self.lead.waiting.clone()));
    }

    pub(in crate::editor) fn prepare_drag(&mut self) {
        if !self.stopped()
            && self.lead.sent.is_none_or(|at| at.elapsed() >= IDLE)
            && let Some(basis) = self.previews.basis.setup()
        {
            self.send_ahead(Request::Prepare(basis));
        }
    }

    fn send_ahead(&mut self, request: Request) {
        self.lead.sent = Some(Instant::now());
        let request = match &self.lead.sender {
            Some(sender) => sender.send(request).err().map(|e| e.0),
            None => Some(request),
        };
        if let Some(request) = request {
            let (sender, requests) = mpsc::channel();
            let _ = sender.send(request);
            self.lead.sender = Some(sender);
            start(requests, &self.windows, &self.replies);
        }
    }

    pub(super) fn confirmed(&self, id: &str) -> bool {
        let without = |nodes: &Option<HashSet<String>>| {
            nodes.as_ref().is_some_and(|nodes| !nodes.contains(id))
        };
        let painting = self.state == State::Rendering || self.stale_preview;
        without(&self.touched)
            && (!painting || without(&self.painting))
            && (self.state != State::Validating || self.making.as_deref() != Some(id))
            && !self.pending.iter().any(|(_, edit)| {
                matches!(edit, Edit::Set { id: node, .. } | Edit::Action { id: node, .. } if node == id)
            })
    }

    pub fn offers(&self, id: &str) -> bool {
        self.confirmed(id) && !self.lead.ahead.contains_key(id)
    }

    pub(super) fn runs_ahead(&self, id: &str) -> bool {
        let lead = &self.lead;
        let whole = lead.in_flight.is_none();
        lead.shown() && whole && lead.node() == Some(id)
    }

    pub(super) fn keep_ahead(&mut self, displays: &mut Displays) -> bool {
        let id = self.lead.node();
        if id.is_some_and(|id| {
            self.confirmed(id) && (displays.contains_key(id) || self.lead.shown())
        }) {
            self.lead.wanted = self.lead.next;
        }
        let mut ahead = std::mem::take(&mut self.lead.ahead);
        ahead.retain(|id, original| {
            if self.confirmed(id) {
                displays
                    .entry(id.clone())
                    .or_insert_with(|| original.clone());
                return false;
            }
            if let Some(next) = displays.remove(id) {
                *original = next;
            }
            true
        });
        self.lead.ahead = ahead;
        !self.lead.ahead.is_empty()
    }

    fn leads(&self, face: &Face) -> bool {
        face.number >= self.lead.wanted
            && face.displays.as_ref().is_some_and(|displays| {
                displays.iter().all(|(id, next)| {
                    let shown = self.previews.displays.get(id);
                    next.error.is_none() && shown.is_some_and(|old| old.same_layout(next))
                })
            })
    }

    pub(in crate::editor) fn receive_ahead(&mut self, face: Face) -> HashSet<String> {
        if self.lead.in_flight == Some(face.number) {
            self.lead.in_flight = None;
        }
        let asked = face.asked;
        let mut changed = HashSet::new();
        let late = !self.lead.shown() && self.lead.painted.is_some_and(|at| asked < at);
        if !late && self.leads(&face) {
            for (id, display) in face.displays.into_iter().flatten() {
                if Arc::ptr_eq(&self.previews.displays[&id], &display) {
                    continue;
                }
                changed.insert(id.clone());
                let old = self.previews.displays.insert(id.clone(), display).unwrap();
                self.lead.ahead.entry(id).or_insert(old);
            }
        } else if !late && face.number >= self.lead.wanted {
            self.lead.leave();
        }
        changed
    }

    pub(super) fn stop(&mut self) {
        self.state = State::Stopped;
        self.lead.reload(&mut self.previews.displays);
    }
}

fn hands(display: &Display, mut visit: impl FnMut(&str)) {
    display.visit_controls(&mut |part| {
        for press in [&part.press, &part.right_press, &part.scroll]
            .into_iter()
            .flatten()
        {
            if let Press::Hand { name, .. } = press {
                visit(name);
            }
        }
        if let Some(Drag::Hand { name, .. }) = &part.drag {
            visit(name);
        }
        if let Some(name) = part.edit.as_ref().and_then(|edit| edit.action.as_deref())
            && name.starts_with("$gemma.hand ")
        {
            visit(name);
        }
    });
}

fn start(requests: mpsc::Receiver<Request>, windows: &Windows, replies: &Replies) {
    let (windows, replies) = (windows.clone(), replies.clone());
    let _ = thread::Builder::new()
        .name("gemma-ahead".into())
        .spawn(move || {
            let mut painter = Painter::default();
            loop {
                let request = match requests.recv_timeout(IDLE) {
                    Ok(request) => request,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        painter = Painter::default();
                        continue;
                    }
                };
                let Draw {
                    number,
                    asked,
                    basis,
                    controls,
                    ahead,
                    popup,
                    faces,
                } = match request {
                    Request::Prepare(basis) => {
                        let _ = painter.presenter.prepare(basis);
                        continue;
                    }
                    Request::Draw(waiting) => match waiting.lock().unwrap().take() {
                        Some(draw) => draw,
                        None => continue,
                    },
                };
                painter.presenter.motion = crate::editor::motion::enabled();
                painter.presenter.windows = windows.shown();
                painter.presenter.popup = popup;
                painter.presenter.faces = faces;
                let frame = painter.presenter.steer(basis, &ahead, controls.ticket);
                let displays = frame.ok().and_then(|frame| {
                    let mut displays =
                        painter
                            .displays
                            .decode(frame.displays, frame.parts, frame.prints);
                    for display in displays.values_mut() {
                        let mut known = true;
                        hands(display, |name| known &= controls.names.contains(name));
                        if !known {
                            return None;
                        }
                        Arc::make_mut(display).source.clone_from(&controls.source);
                    }
                    (!frame.transitioning).then_some(displays)
                });
                let face = Face {
                    number,
                    asked,
                    displays,
                };
                if replies.unbounded_send(Reply::Ahead(face)).is_err() {
                    break;
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::sources::Paths;
    use futures::StreamExt;
    use gemma_shared::Real as _;

    type Events = futures::channel::mpsc::UnboundedReceiver<Reply>;

    async fn dial() -> (tempfile::TempDir, Worker, Events) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        std::fs::create_dir(root.join("nodes")).unwrap();
        std::fs::write(
            root.join("nodes/dial.js"),
            r#"export default {
              settings: { at: setting(number(), 0) },
              display: ({at}) => gp.text(String(at)).size(120, 28).onDrag({at: ({x,held}) => held ? x : undefined}),
            }"#,
        ).unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"dial"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        settle(&mut worker, &mut events).await;
        worker.begin_drag("n");
        worker.asleep = true;
        (folder, worker, events)
    }

    async fn settle(worker: &mut Worker, events: &mut Events) {
        worker.asleep = false;
        while !worker.drawn() || worker.lead.in_flight.is_some() {
            worker.request(vec!["n".into()], None);
            if !worker.drawn() || worker.lead.in_flight.is_some() {
                worker
                    .receive(crate::patience::soon(events.next()).await.unwrap())
                    .unwrap();
            }
        }
    }

    fn press(worker: &Worker) -> impl Fn(&mut Worker, f64, bool, bool) -> bool + use<> {
        let display = &worker.previews.displays["n"];
        let Some(Drag::Hand { name, .. }) = &display.card.as_ref().unwrap().root.drag else {
            panic!()
        };
        let (name, source) = (name.clone(), display.source.clone());
        move |worker, x, begin, held| {
            let event = json!({"gesture":"drag","begin":begin,"held":held,"x":x,"y":0.5});
            worker.act("n", &name, event, &source)
        }
    }

    async fn shown(worker: &mut Worker, events: &mut Events, expected: &str) {
        while worker.lead.in_flight.is_some() {
            worker
                .receive(crate::patience::soon(events.next()).await.unwrap())
                .unwrap();
        }
        let root = &worker.previews.displays["n"].card.as_ref().unwrap().root;
        assert_eq!(root.text.as_deref(), Some(expected));
    }

    #[tokio::test]
    async fn a_second_drag_on_the_preview_keeps_its_last_held_position() {
        let (_folder, mut worker, mut events) = dial().await;
        let first = press(&worker);
        assert!(first(&mut worker, 0.25, true, true));
        assert!(first(&mut worker, 0.25, false, false));
        shown(&mut worker, &mut events, "0.25").await;
        let second = press(&worker);
        assert!(second(&mut worker, 0.5, true, true));
        assert!(second(&mut worker, 0.875, false, true));
        shown(&mut worker, &mut events, "0.875").await;
        assert!(second(&mut worker, 0.875, false, false));
        settle(&mut worker, &mut events).await;
        assert_eq!(worker.snapshot.graph.nodes[0].config["at"], 0.875);
        shown(&mut worker, &mut events, "0.875").await;
    }

    #[tokio::test]
    async fn a_stopped_worker_restores_the_last_graph_display() {
        let (_folder, mut worker, mut events) = dial().await;
        let drag = press(&worker);
        assert!(drag(&mut worker, 0.25, true, true));
        shown(&mut worker, &mut events, "0.25").await;
        assert!(drag(&mut worker, 0.75, false, true));
        let late = crate::patience::soon(events.next()).await.unwrap();
        worker.jobs = Arc::new(mpsc::channel().0);
        worker.asleep = false;
        worker.dispatch_controls();
        assert!(worker.stopped());
        assert!(!drag(&mut worker, 1., false, true));
        worker.receive(late).unwrap();
        shown(&mut worker, &mut events, "0").await;
    }

    #[tokio::test]
    async fn a_full_queue_refuses_both_the_edit_and_its_preview() {
        let (_folder, mut worker, _events) = dial().await;
        for _ in 0..super::super::MAX_PENDING {
            worker.queue(Edit::Transport(super::super::Command::Pause));
        }
        assert!(!press(&worker)(&mut worker, 0.25, true, true));
        worker.scrub_field("n", "at", json!(0.75), Instant::now());
        assert_eq!(worker.snapshot.interfaces["n"].config["at"], 0.);
        assert!(worker.lead.in_flight.is_none());
    }

    #[tokio::test]
    async fn a_held_control_runs_ahead_until_the_graph_has_its_last_position() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        std::fs::create_dir(root.join("nodes")).unwrap();
        std::fs::write(
            root.join("nodes/dial.js"),
            r#"export default {
              settings: { more: setting(number(), 0) }, outputs: { twice: number() },
              inputs: ({ more }) => ({ at: input(number(), 0.2), ...(more && { extra: number() }) }),
              execute: ({ at }) => ({ twice: at * 2 }),
              display: ({at}, {twice}) => gp.text(at + " " + twice).size(120, 28).edit("at"),
            }"#,
        )
        .unwrap();
        std::fs::write(
            root.join("workspace.json"),
            r#"{"nodes":{"n":{"kind":"dial"},"other":{"kind":"dial"}}}"#,
        )
        .unwrap();
        let (mut worker, mut events) = Worker::start_at(Paths { root });
        let ids = ["n", "other"].map(str::to_owned);
        let text = |worker: &Worker| {
            let display = &worker.previews.displays["n"];
            assert_eq!(display.error, None);
            display.card.as_ref().unwrap().root.text.clone().unwrap()
        };
        let pull = |worker: &mut Worker, id: &str, name: &str, begin: bool, dx: f64| {
            let event = json!({"gesture":"drag","begin":begin,"binding":name,"path":"","pixels":dx,"rules":{"step":1}});
            assert!(worker.action(id, EDIT_ACTION, event));
        };
        let drag = |worker: &mut Worker, name: &str, begin: bool, dx: f64| {
            pull(worker, "n", name, begin, dx);
        };
        worker.receive(events.next().await.unwrap()).unwrap();
        while !worker.drawn() {
            worker.request(ids.to_vec(), None);
            if !worker.drawn() {
                worker.receive(events.next().await.unwrap()).unwrap();
            }
        }
        assert_eq!(text(&worker), "0.2 0.4");

        worker.lag = Duration::ZERO;
        worker.refresh.cost = Duration::ZERO;
        drag(&mut worker, "at", true, 0.);
        assert!(worker.lead.node().is_none());
        worker.lag = Duration::from_secs(1);
        while !worker.drawn() {
            worker.receive(events.next().await.unwrap()).unwrap();
            worker.request(ids.to_vec(), None);
        }

        worker.lag = Duration::ZERO;
        worker.refresh.cost = Duration::ZERO;
        worker.prepare_drag();
        worker.begin_drag("n");
        let mut late = vec![];
        let mut first = None;
        for (step, expected) in [(0, "0.2 0.4"), (1, "0.7 1.4"), (2, "0.9 1.8")] {
            if step < 2 {
                drag(&mut worker, "at", step == 0, 0.5 * f64::from(step));
            } else {
                let typed =
                    json!({"gesture":"type","begin":true,"text":"0.9","binding":"at","rules":{}});
                assert!(worker.action("n", EDIT_ACTION, typed));
            }
            let preview = loop {
                match events.next().await.unwrap() {
                    reply @ Reply::Ahead(_) => break reply,
                    reply => late.push(reply),
                }
            };
            if step == 0 {
                first = Some(preview);
            } else {
                if let Some(press) = first.take() {
                    worker.receive(press).unwrap();
                    assert_eq!(text(&worker), "0.2 0.4");
                }
                worker.receive(preview).unwrap();
            }
            assert_eq!(text(&worker), expected);
            assert_eq!(worker.snapshot.interfaces["n"].config["at"], 0.2);
        }
        worker.lag = Duration::from_secs(1);
        pull(&mut worker, "other", "at", true, 0.);
        assert_eq!(worker.lead.node(), Some("other"));
        let mut late = late.into_iter();
        while !worker.drawn() {
            let reply = match late.next() {
                Some(reply) => reply,
                None => events.next().await.unwrap(),
            };
            worker.receive(reply).unwrap();
            worker.request(ids.to_vec(), None);
            assert!(text(&worker).starts_with("0.9 "), "{}", text(&worker));
        }
        assert_eq!(text(&worker), "0.9 1.8");
        assert_eq!(worker.snapshot.graph.nodes[0].config["at"], 0.9);
        assert!(worker.lead.ahead.is_empty());

        while worker.lead.in_flight.is_some() {
            worker.receive(events.next().await.unwrap()).unwrap();
        }
        worker.lag = Duration::from_secs(1);
        pull(&mut worker, "other", "at", true, 0.);
        drag(&mut worker, "at", true, 0.);
        drag(&mut worker, "at", false, 0.5);
        let mut late = vec![];
        while !worker.drawn() {
            match events.next().await.unwrap() {
                reply @ Reply::Ahead(_) => late.push(reply),
                reply => worker.receive(reply).unwrap(),
            }
            worker.request(ids.to_vec(), None);
        }
        for reply in std::mem::take(&mut late) {
            worker.receive(reply).unwrap();
        }
        while worker.lead.in_flight.is_some() {
            worker.receive(events.next().await.unwrap()).unwrap();
        }
        assert_eq!(text(&worker), "1.4 2.8");
        assert!(worker.lead.ahead.is_empty());
        drag(&mut worker, "at", false, 0.6);
        while worker.lead.in_flight.is_some() {
            match events.next().await.unwrap() {
                reply @ Reply::Ahead(_) => worker.receive(reply).unwrap(),
                reply => late.push(reply),
            }
        }
        assert_eq!(text(&worker), "1.5 3");
        for reply in late {
            worker.receive(reply).unwrap();
        }
        while !worker.drawn() {
            worker.request(ids.to_vec(), None);
            if !worker.drawn() {
                worker.receive(events.next().await.unwrap()).unwrap();
            }
        }
        assert_eq!(text(&worker), "1.5 3");

        worker.lag = Duration::from_secs(1);
        drag(&mut worker, "more", true, 1.);
        assert!(worker.lead.node().is_some());
        while !worker.drawn() || worker.lead.in_flight.is_some() {
            worker.receive(events.next().await.unwrap()).unwrap();
            worker.request(ids.to_vec(), None);
        }
        assert!(worker.lead.ahead.is_empty());
        assert_eq!(text(&worker), "1.5 3");
        assert!(worker.snapshot.interfaces["n"].inputs.contains_key("extra"));
    }
}
