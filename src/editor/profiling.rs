use super::{Editor, Tabs};
use crate::profile::{self, Ask, NodeInfo, State};
use futures::{StreamExt as _, channel::mpsc};
use gemma::profiler::{self, Span};
use gpui::{AnyElement, Context, IntoElement as _, Styled as _, canvas};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

const BEAT: Duration = Duration::from_millis(10);

impl Tabs {
    pub(super) fn serve_profile(cx: &mut Context<Self>) {
        let (questions, mut asked) = mpsc::unbounded();
        profile::serve(super::project_root(), move |ask| {
            let _ = questions.unbounded_send(ask);
        });
        cx.spawn(async move |this, cx| {
            while let Some(ask) = asked.next().await {
                match ask {
                    Ask::Watch => cx.spawn(async move |cx| beat(cx).await).detach(),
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

impl Editor {
    fn profile_state(&self) -> State {
        let worker = &self.worker;
        let nodes = worker.snapshot.graph.nodes.iter().map(|node| {
            let entry = worker.library.get(&node.kind);
            let kind = entry.map_or(&node.kind, |entry| &entry.stem);
            let info = NodeInfo {
                kind: kind.clone(),
                title: worker.title(&worker.snapshot, node).to_owned(),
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
