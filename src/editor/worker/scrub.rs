use super::{Edit, Job, NUMBER_ACTION, Replies, Reply, Sources, Worker};
use crate::editor::{catalog::BUDGET, controls::Field};
use serde_json::{Value, json};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(serde::Deserialize)]
pub(in crate::editor) struct Readout {
    pub value: f64,
    pub edit: Option<String>,
    pub text: String,
    pub unit: String,
}

pub(super) struct Sample {
    epoch: u64,
    event: Value,
}

#[derive(Default)]
pub(super) struct Feedback {
    sender: Option<mpsc::Sender<Option<Sample>>>,
    epoch: u64,
    field: Option<Field>,
    readout: Option<Readout>,
    in_flight: Option<u64>,
    latest: Option<Sample>,
    continuing: bool,
}

impl Feedback {
    pub(super) fn previews(&self, edit: &Edit) -> bool {
        let Some(field) = &self.field else {
            return false;
        };
        matches!(edit, Edit::Action { id, name, event }
            if name == NUMBER_ACTION && *id == field.target.node
                && event["binding"] == field.target.key
                && event["path"] == field.path
                && matches!(event["gesture"]["kind"].as_str(), Some("scrub" | "parse")))
    }

    pub(super) fn settle(&mut self) {
        self.epoch += 1;
        self.field = None;
        self.readout = None;
        self.latest = None;
        self.continuing = false;
    }

    pub(super) fn reload(&mut self) {
        self.settle();
        self.sender = None;
        self.in_flight = None;
    }

    fn send(&mut self, sample: Sample) {
        if self.in_flight.is_some() {
            self.latest = Some(sample);
        } else if let Some(tx) = &self.sender {
            let epoch = sample.epoch;
            self.in_flight = tx.send(Some(sample)).ok().map(|_| epoch);
        }
    }

    pub(super) fn receive(&mut self, epoch: u64, readout: Option<Readout>) {
        if self.in_flight != Some(epoch) {
            return;
        }
        if epoch == self.epoch {
            self.readout = readout;
        }
        self.in_flight = None;
        if let Some(sample) = self.latest.take() {
            self.send(sample);
        }
    }
}

impl Worker {
    pub(in crate::editor) fn scrub_readout(&self, field: &Field) -> Option<&Readout> {
        self.scrub
            .readout
            .as_ref()
            .filter(|_| self.scrub.field.as_ref() == Some(field))
    }

    pub(in crate::editor) fn scrubbed(&self) -> Option<&String> {
        let field = self.scrub.field.as_ref();
        field
            .filter(|_| self.scrub.readout.is_some())
            .map(|field| &field.target.node)
    }

    pub(in crate::editor) fn start_scrub(&mut self) {
        self.scrub.continuing = false;
        if self
            .scrub
            .sender
            .as_ref()
            .is_some_and(|tx| tx.send(None).is_ok())
        {
            return;
        }
        let (sender, requests) = mpsc::channel();
        let _ = sender.send(None);
        self.scrub.sender = Some(sender);
        let _ = self.jobs.send(Job::StartScrub(requests));
    }

    pub(in crate::editor) fn edit_number(&mut self, field: &Field, gesture: Value) {
        let id = &field.target.node;
        let motion = gesture["kind"] == "scrub";
        let typed = gesture["kind"] == "parse";
        let event = json!({
            "binding": field.target.key, "path": field.path, "profile": field.profile, "gesture": gesture,
            "min": field.min, "max": field.max, "integer": field.integer, "precise": field.precise, "step":field.increment
        });
        if motion
            && self.scrub.continuing
            && self.scrub.field.as_ref() == Some(field)
            && let Some((stamp, edit)) = self.pending.back_mut()
            && self.scrub.previews(edit)
            && let Edit::Action { event: last, .. } = edit
            && last["gesture"]["kind"] == "scrub"
        {
            stamp.at = Instant::now();
            *last = event.clone();
        } else if !self.action(id, NUMBER_ACTION, event.clone()) {
            return;
        }
        if motion || typed {
            if self.scrub.sender.is_none() {
                self.start_scrub();
            }
            if typed || self.scrub.field.as_ref() != Some(field) {
                self.scrub.settle();
                self.scrub.field = Some(field.clone());
            }
            self.scrub.send(Sample {
                epoch: self.scrub.epoch,
                event,
            });
        }
        self.scrub.continuing = motion;
    }
}

pub(super) fn start(
    sources: &Sources,
    requests: mpsc::Receiver<Option<Sample>>,
    replies: &Replies,
) {
    let root = sources.project.root.clone();
    let prelude = sources.prelude.clone();
    let ui = sources.ui.clone();
    let scripts = sources.scripts.clone();
    let replies = replies.clone();
    let _ = thread::Builder::new()
        .name("gemma-scrub".into())
        .spawn(move || {
            let mut engine = None;
            loop {
                let request = match requests.recv_timeout(Duration::from_secs(30)) {
                    Ok(request) => request,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        engine = None;
                        continue;
                    }
                };
                if engine.is_none() {
                    engine = gemma::Engine::in_project_with_scripts(
                        &root,
                        &prelude,
                        Some(BUDGET),
                        &ui,
                        scripts.clone(),
                    )
                    .ok();
                }
                let Some(sample) = request else { continue };
                let readout = engine
                    .as_mut()
                    .and_then(|js| js.preview_number(&sample.event).ok())
                    .and_then(|value| serde_json::from_value(value).ok());
                if replies
                    .unbounded_send(Reply::Scrub(sample.epoch, readout))
                    .is_err()
                {
                    break;
                }
            }
        });
}
