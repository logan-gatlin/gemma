use super::{Drag, Editor, Tabs};
use crate::{
    profile::{self, Ask, NodeInfo, State},
    touch,
};
use futures::{StreamExt as _, channel::mpsc};
use gemma::profiler::{self, Span};
use gpui::{AnyElement, Context, IntoElement as _, Styled as _, Window, canvas};
use serde_json::json;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

const SOON: Duration = Duration::from_millis(200);
const BEAT: Duration = Duration::from_millis(10);

impl Tabs {
    pub(super) fn serve_profile(window: &mut Window, cx: &mut Context<Self>) {
        let (questions, mut asked) = mpsc::unbounded();
        profile::serve(super::project_root(), move |ask| {
            let _ = questions.unbounded_send(ask);
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Some(ask) = asked.next().await {
                match ask {
                    Ask::Watch => cx.spawn(async move |cx| beat(cx).await).detach(),
                    Ask::Seek(card, reply) => {
                        let card = Some(card).filter(|card| !card.is_empty());
                        let marked =
                            this.update(cx, |tabs, cx| tabs.mark_seen(card.as_deref(), cx));
                        if marked.is_err() {
                            break;
                        }
                        if card.is_some() {
                            cx.background_executor().timer(SOON).await;
                        }
                        let seen = this.update_in(cx, |tabs, window, cx| {
                            tabs.seen(card.as_deref(), window, cx)
                        });
                        if let Ok(seen) = seen {
                            let _ = reply.send(seen);
                        }
                    }
                    Ask::State(owner, reply) => {
                        let Ok(state) = this.update(cx, |tabs, cx| {
                            let editor = tabs.front.read(cx);
                            (editor.worker.owner == owner).then(|| editor.profile_state())
                        }) else {
                            break;
                        };
                        if let Some(state) = state {
                            let _ = reply.send(state);
                        }
                    }
                }
            }
        })
        .detach();
    }
}

impl Tabs {
    pub(super) fn serve_touch(window: &mut Window, cx: &mut Context<Self>) {
        let mut asked = crate::touch::watch(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            while let Some(ask) = asked.next().await {
                match ask {
                    touch::Ask::Alive(at) => {
                        let Ok(dirty) = cx.update(|window, _| window.is_dirty()) else {
                            break;
                        };
                        touch::alive(at, dirty);
                    }
                    touch::Ask::Scene(whole, reply) => {
                        let scene = this.update_in(cx, |tabs, window, cx| {
                            let editor = tabs.front.clone();
                            let mut scene =
                                editor.update(cx, |editor, _| editor.slow_scene(whole, window));
                            scene.facts["an AI at work"] = json!(tabs.hand.holder.is_some());
                            scene
                        });
                        if let Ok(scene) = scene {
                            let _ = reply.send(scene);
                        }
                    }
                }
            }
        })
        .detach();
    }
}

impl Editor {
    fn slow_scene(&mut self, whole: bool, window: &Window) -> touch::Scene {
        let worker = &self.worker;
        let graph = &worker.snapshot.graph;
        let mut names = BTreeMap::new();
        let mut kinds = BTreeMap::<&str, usize>::new();
        for node in &graph.nodes {
            let kind = worker.library.get(&node.kind);
            let kind = kind.map_or(node.kind.as_str(), |entry| entry.stem.as_str());
            *kinds.entry(kind).or_default() += 1;
            names.insert(
                node.id.clone(),
                (worker.title(node).to_owned(), kind.to_owned()),
            );
        }
        let seen = self.canvas.in_sight();
        let seen = seen
            .iter()
            .map(|id| names.get(id).map_or(id, |(title, _)| title));
        let size = window.viewport_size();
        let card = window.gpu_specs();
        let facts = json!({
            "window": [f32::from(size.width), f32::from(size.height)],
            "density": window.scale_factor(),
            "graphics card": card.map(|card| format!("{} {}", card.device_name, card.driver_info)),
            "kinds": kinds,
            "cables": graph.connections.len(),
            "groups": graph.groups.len(),
            "view": [self.camera.pan.x, self.camera.pan.y, self.camera.scale()],
            "in sight": seen.collect::<Vec<_>>(),
            "running": worker.status.runs(),
            "speed": worker.status.speed,
            "ticks": graph.ticks,
            "exports": self.exports.len(),
            "films": self.film.is_some(),
        });
        let ready = whole && !worker.starting();
        let sizes = ready.then(|| worker.ask(|live| live.sizes().unwrap_or_default()));
        let root = worker.file().and_then(|file| file.parent());
        let root = root.map(std::path::Path::to_owned);
        let workspace = (ready && root.is_some()).then(|| {
            let layout = self.layout();
            let workspace = self.worker.capture(layout);
            Box::new(move || workspace.text()) as Box<dyn FnOnce() -> String + Send>
        });
        touch::Scene {
            root,
            names,
            facts,
            sizes,
            workspace,
        }
    }
}

impl Editor {
    pub(super) fn tell_drag(&self) {
        thread_local!(static SHOWN: std::cell::Cell<[usize; 3]> = const { std::cell::Cell::new([0; 3]) });
        let shown = [
            usize::from(self.library_open()),
            usize::from(self.popup.is_some() || self.picker.is_some() && !self.library_open()),
            self.levels.groups().len(),
        ];
        let was = SHOWN.replace(shown);
        if shown[0] > was[0] {
            crate::touch::does(crate::touch::LIBRARY, "", "");
        } else if shown[1] > was[1] {
            crate::touch::does(crate::touch::MENU, "", "");
        } else if shown[2] != was[2] {
            crate::touch::does(crate::touch::GROUP, "", "");
        }
        let (verb, node) = match &self.drag {
            Some(Drag::Create { kind, .. }) => ("carried", kind.as_str()),
            Some(Drag::Swap(swap, _)) => ("carried", swap.kind.as_str()),
            Some(Drag::Move(carry)) => ("moved", carry.grip().as_str()),
            Some(Drag::Clip(_)) => ("moved a clip", ""),
            Some(Drag::Marquee { .. }) => ("selected cards", ""),
            Some(Drag::Pan { .. }) => ("moved the canvas", ""),
            Some(Drag::Wire { .. }) => ("pulled a cable", ""),
            Some(Drag::Jack { socket, .. }) => ("pulled a cable", socket.endpoint.node.as_str()),
            Some(Drag::Control(_)) | None => return,
        };
        crate::touch::does(verb, node, "");
    }
}

impl Editor {
    fn profile_state(&self) -> State {
        let worker = &self.worker;
        let nodes = worker.snapshot.graph.nodes.iter().map(|node| {
            let entry = worker.library.get(&node.kind);
            let kind = entry.map_or(&node.kind, |entry| &entry.stem);
            let info = NodeInfo {
                kind: kind.clone(),
                title: worker.title(node).to_owned(),
                file: worker.snapshot.project.nodes.get(kind).cloned(),
            };
            (node.id.clone(), info)
        });
        State {
            running: worker.status.runs(),
            ticks: worker.snapshot.graph.ticks,
            rate: worker.status.rate,
            fault: worker.status.fault.clone(),
            nodes: nodes.collect(),
        }
    }
}

async fn beat(cx: &mut gpui::AsyncApp) {
    let epoch = profiler::recording();
    while epoch.is_some() && profiler::recording() == epoch {
        let due = Instant::now() + BEAT;
        cx.background_executor().timer(BEAT).await;
        profiler::record("main thread: delay", due.elapsed());
    }
}

pub(super) struct Phases {
    whole: Option<Span>,
    now: Rc<RefCell<Option<Span>>>,
}

impl Phases {
    pub fn begin() -> Self {
        let whole = profiler::span("frame");
        let now = Rc::new(RefCell::new(profiler::span("frame: build")));
        Self { whole, now }
    }

    fn enter(&self, stage: Option<&'static str>) -> impl FnOnce() + use<> {
        let now = self.now.clone();
        move || {
            now.take();
            *now.borrow_mut() = stage.and_then(profiler::span);
        }
    }

    pub fn built(&self) {
        self.enter(Some("frame: layout"))();
    }

    pub fn elements(&mut self) -> Option<(AnyElement, AnyElement)> {
        let whole = self.whole.take()?;
        let enter = |stage| self.enter(stage);
        let (place, placed) = (enter(Some("frame: place")), enter(None));
        let (paint, painted) = (enter(Some("frame: paint")), enter(None));
        let first = canvas(move |_, _, _| place(), move |_, _, _, _| paint());
        let last = canvas(
            move |_, _, _| placed(),
            move |_, _, _, _| {
                painted();
                drop(whole);
            },
        );
        Some((
            first.absolute().into_any_element(),
            last.absolute().into_any_element(),
        ))
    }
}

#[derive(Default)]
pub(super) struct Cost {
    pub total: f64,
    pub longest: f64,
    pub calls: u64,
    pub cpu: Option<f64>,
}

#[derive(Default)]
pub(super) struct Ranking {
    pub total: f64,
    pub nodes: Vec<(String, Cost)>,
}

pub(super) struct Sample {
    pub seconds: f64,
    pub runs: Ranking,
    pub cards: Ranking,
    pub background: Ranking,
    pub unassigned: f64,
}

impl Sample {
    pub fn of(recording: profiler::Recording) -> Self {
        let mut unassigned = 0.;
        let (mut runs, mut cards, mut background) = Default::default();
        for row in recording.rows {
            let Some(id) = row.node else {
                if row.stage.starts_with("javascript: ") {
                    unassigned += row.total_ms;
                }
                continue;
            };
            let stage = row.stage.as_str();
            if matches!(stage, "execute" | "preview" | "look" | "display") {
                unassigned -= row.total_ms;
            }
            let costs: &mut std::collections::BTreeMap<String, Cost> = match stage {
                "execute" | "cpu" => &mut runs,
                "preview" | "look" | "display" | "card: print" | "card: build" | "card: paint" => {
                    &mut cards
                }
                "background" => &mut background,
                _ => continue,
            };
            let cost = costs.entry(id).or_default();
            if stage == "cpu" {
                cost.cpu = Some(row.total_ms);
            } else {
                cost.total += row.total_ms;
                cost.longest = cost.longest.max(row.max_ms);
                cost.calls += row.count;
            }
        }
        let rank = |costs: std::collections::BTreeMap<String, Cost>| {
            let total = costs.values().map(|cost| cost.total).sum();
            let mut nodes: Vec<_> = costs.into_iter().collect();
            nodes.sort_by(|a, b| b.1.total.total_cmp(&a.1.total));
            Ranking { total, nodes }
        };
        Self {
            seconds: recording.seconds,
            runs: rank(runs),
            cards: rank(cards),
            background: rank(background),
            unassigned: unassigned.max(0.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_are_ranked_by_elapsed_work_without_adding_nested_clocks() {
        let row = |stage: &str, node: Option<&str>, count, total_ms: f64, max_ms| profiler::Row {
            stage: stage.into(),
            node: node.map(str::to_owned),
            count,
            total_ms,
            avg_ms: total_ms / count as f64,
            p95_ms: None,
            max_ms,
            running: false,
        };
        let sample = Sample::of(profiler::Recording {
            seconds: 5.,
            counters: Default::default(),
            rows: vec![
                row("request: advance", None, 10, 180., 60.),
                row("javascript: advance", None, 10, 150., 55.),
                row("execute", Some("stall"), 1, 50., 50.),
                row("execute", Some("steady"), 10, 80., 8.),
                row("cpu", Some("steady"), 10, 70., 7.),
                row("display", Some("steady"), 2, 10., 5.),
                row("card: paint", Some("steady"), 2, 8., 4.),
                row("background", Some("stall"), 1, 800., 800.),
            ],
        });
        let (first, cost) = &sample.runs.nodes[0];
        assert_eq!(first, "steady");
        assert_eq!((cost.calls, cost.longest, cost.cpu), (10, 8., Some(70.)));
        assert_eq!(sample.runs.nodes[1].1.longest, 50.);
        assert_eq!(sample.runs.total, 130.);
        assert_eq!(sample.cards.total, 18.);
        assert_eq!(sample.background.total, 800.);
        assert_eq!(sample.unassigned, 10.);
    }
}
