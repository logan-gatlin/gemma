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
                    Ask::State(reply) => {
                        let Ok(state) =
                            this.update(cx, |tabs, cx| tabs.front().read(cx).profile_state())
                        else {
                            break;
                        };
                        let _ = reply.send(state);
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
            let spec = worker.snapshot.interfaces.get(&node.id);
            let own = spec.and_then(|spec| spec.labels.title.as_ref());
            let name = entry.map_or(kind, |entry| &entry.metadata.name);
            let info = NodeInfo {
                kind: kind.clone(),
                title: own.unwrap_or(name).clone(),
                file: worker.snapshot.project.nodes.get(kind).cloned(),
            };
            (node.id.clone(), info)
        });
        State {
            running: worker.status.runs(),
            simulation_hz: worker.snapshot.graph.simulation_hz,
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
