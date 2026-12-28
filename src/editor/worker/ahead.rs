use super::{EDIT_ACTION, Edit, Job, Painter, Replies, Reply, State, Worker};
use crate::editor::{display::Display, windows::Windows};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_millis(33);
const IDLE: Duration = Duration::from_secs(120);

type Displays = BTreeMap<String, Arc<Display>>;
type Step = (Option<String>, Value);

pub(super) enum Request {
    Prepare(gemma::Basis),
    Draw {
        number: u64,
        basis: gemma::Basis,
        ahead: gemma::Ahead,
        popup: Value,
        faces: Arc<Value>,
    },
}

pub struct Face {
    number: u64,
    pub displays: Option<Displays>,
}

#[derive(Default)]
pub(super) struct Lead {
    sender: Option<mpsc::Sender<Request>>,
    sent: Option<Instant>,
    node: Option<String>,
    start: Option<gemma::Basis>,
    steps: Vec<Step>,
    in_flight: Option<(u64, Instant)>,
    pub(super) painted: Option<Instant>,
    next: u64,
    wanted: u64,
    ahead: HashSet<String>,
}

impl Lead {
    fn leave(&mut self) {
        self.node = None;
        self.start = None;
        self.steps.clear();
        self.wanted = self.next;
    }

    fn give_up(&mut self) {
        if let Some(id) = &self.node {
            self.ahead.remove(id);
        }
        self.leave();
    }

    pub(super) fn end(&mut self) {
        self.leave();
        self.ahead.clear();
    }

    fn shown(&self) -> bool {
        (self.node.as_ref()).is_some_and(|id| self.ahead.contains(id))
    }

    pub(super) fn reload(&mut self) {
        self.end();
        self.sender = None;
        self.sent = None;
        self.in_flight = None;
    }

    fn push(&mut self, step: Step) {
        self.wanted = self.wanted.min(self.next);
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
        match self.steps.last_mut() {
            Some(last) if same(last, &step) => *last = step,
            _ => self.steps.push(step),
        }
    }
}

pub(super) fn moves(event: &Value) -> bool {
    event["gesture"] == "drag" && event["begin"] == false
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
        let leads = self.lead.node.as_deref() == Some(id);
        if start && self.confirmed(id) {
            if !leads {
                self.lead.leave();
                if !self.unfinished.contains_key(id) && self.refresh.cost.max(self.lag) < PATIENCE {
                    return;
                }
            }
            self.lead.start = self.previews.basis.only(id);
            if self.lead.start.is_none() {
                return self.lead.give_up();
            }
            self.lead.node = Some(id.to_owned());
            self.lead.steps.clear();
        } else if !leads {
            return;
        }
        self.lead.push(step);
        self.ask_ahead();
    }

    pub(in crate::editor) fn prepare_drag(&mut self) {
        if self.lead.sent.is_none_or(|at| at.elapsed() >= IDLE)
            && let Some(basis) = self.previews.basis.setup()
        {
            self.send_ahead(Request::Prepare(basis));
        }
    }

    fn ask_ahead(&mut self) {
        if self.lead.in_flight.is_some() || self.lead.steps.is_empty() {
            return;
        }
        let Some(id) = &self.lead.node else { return };
        let start = self.lead.start.take();
        let begin = start.is_some();
        let Some(basis) = start.or_else(|| self.previews.basis.only(id)) else {
            return self.lead.give_up();
        };
        let number = self.lead.next;
        let steps = std::mem::take(&mut self.lead.steps);
        self.send_ahead(Request::Draw {
            number,
            basis,
            ahead: gemma::Ahead { begin, steps },
            popup: json!(self.popup),
            faces: self.faces.clone(),
        });
        self.lead.in_flight = Some((number, Instant::now()));
        self.lead.next += 1;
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
            let _ = self.jobs.send(Job::StartAhead(requests));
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
        self.confirmed(id) && !self.lead.ahead.contains(id)
    }

    pub(super) fn runs_ahead(&self, id: &str) -> bool {
        let lead = &self.lead;
        let whole = lead.in_flight.is_none() && lead.steps.is_empty();
        lead.shown() && whole && lead.node.as_deref() == Some(id)
    }

    pub(super) fn keep_ahead(&mut self, displays: &mut Displays) -> bool {
        let id = self.lead.node.as_ref();
        if id.is_some_and(|id| displays.contains_key(id) && self.confirmed(id)) {
            self.lead.wanted = self.lead.next + u64::from(!self.lead.steps.is_empty());
        }
        let mut ahead = std::mem::take(&mut self.lead.ahead);
        ahead.retain(|id| !self.confirmed(id));
        displays.retain(|id, _| !ahead.contains(id));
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
        let answers = |(number, _): &mut (u64, Instant)| *number == face.number;
        let Some((_, asked)) = self.lead.in_flight.take_if(answers) else {
            return HashSet::new();
        };
        let mut changed = HashSet::new();
        let late = !self.lead.shown() && self.lead.painted.is_some_and(|at| asked < at);
        if !late && self.leads(&face) {
            self.lead.ahead.extend(self.lead.node.clone());
            for (id, display) in face.displays.into_iter().flatten() {
                changed.insert(id.clone());
                self.previews.displays.insert(id, display);
            }
        } else if !late && face.number >= self.lead.wanted {
            self.lead.give_up();
        }
        self.ask_ahead();
        changed
    }
}

pub(super) fn start(requests: mpsc::Receiver<Request>, windows: &Windows, replies: &Replies) {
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
                let (number, basis, ahead, popup, faces) = match request {
                    Request::Prepare(basis) => {
                        let _ = painter.presenter.prepare(basis);
                        continue;
                    }
                    Request::Draw {
                        number,
                        basis,
                        ahead,
                        popup,
                        faces,
                    } => (number, basis, ahead, popup, faces),
                };
                painter.presenter.motion = crate::editor::motion::enabled();
                painter.presenter.windows = windows.shown();
                painter.presenter.popup = popup;
                painter.presenter.faces = faces;
                let frame = painter.presenter.steer(basis, &ahead);
                let displays = frame.ok().and_then(|frame| {
                    let displays =
                        painter
                            .displays
                            .decode(frame.displays, frame.parts, frame.prints);
                    (!frame.transitioning).then_some(displays)
                });
                let face = Face { number, displays };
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
        assert!(worker.lead.node.is_none());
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
        for (step, expected) in [(0, "0.2 0.4"), (1, "0.7 1.4"), (2, "0.9 1.8")] {
            if step < 2 {
                drag(&mut worker, "at", step == 0, 0.5 * f64::from(step));
            } else {
                let typed =
                    json!({"gesture":"type","begin":true,"text":"0.9","binding":"at","rules":{}});
                assert!(worker.action("n", EDIT_ACTION, typed));
            }
            loop {
                match events.next().await.unwrap() {
                    reply @ Reply::Ahead(_) => break worker.receive(reply).unwrap(),
                    reply => late.push(reply),
                }
            }
            assert_eq!(text(&worker), expected);
            assert_eq!(worker.snapshot.interfaces["n"].config["at"], 0.2);
        }
        worker.lag = Duration::from_secs(1);
        pull(&mut worker, "other", "at", true, 0.);
        assert_eq!(worker.lead.node.as_deref(), Some("other"));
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
        assert!(worker.lead.node.is_some());
        while !worker.drawn() || worker.lead.in_flight.is_some() {
            worker.receive(events.next().await.unwrap()).unwrap();
            worker.request(ids.to_vec(), None);
        }
        assert!(worker.lead.ahead.is_empty());
        assert_eq!(text(&worker), "1.5 3");
        assert!(worker.snapshot.interfaces["n"].inputs.contains_key("extra"));
    }
}
