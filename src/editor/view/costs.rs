use super::{
    palette::{CREAM, CREASE, FADED, INK, ORANGE, SKY, YELLOW},
    *,
};
use crate::editor::{
    groups::Levels,
    profiling::{Cost, Ranking, Sample},
    workspace::Viewport,
};

use std::sync::{Arc, Mutex};

const WINDOW: Duration = Duration::from_secs(5);
const MARKS: [u32; 3] = [ORANGE, YELLOW, SKY];

pub(in crate::editor) struct Costs {
    paths: HashMap<String, String>,
    watching: Option<Watching>,
    sample: Option<Sample>,
    track: Track,
    rank: usize,
    previous: Option<Previous>,
}

struct Watching {
    _session: Arc<Mutex<Option<gemma::profiler::Session>>>,
    _task: gpui::Task<()>,
}

struct Previous {
    camera: Camera,
    levels: Levels,
    viewport: Viewport,
    selected: HashSet<String>,
    wire: Option<Connection>,
}

#[derive(Clone, Copy, PartialEq)]
enum Track {
    Run,
    Card,
    Background,
}

impl Track {
    fn ranking(self, sample: &Sample) -> &Ranking {
        match self {
            Self::Run => &sample.runs,
            Self::Card => &sample.cards,
            Self::Background => &sample.background,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Run => "Run time",
            Self::Card => "Cards",
            Self::Background => "Background",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Run => {
                "Elapsed time in node calls, including waits. CPU covers just the calling thread."
            }
            Self::Card => "Previewing data, display code and drawing cards in the editor.",
            Self::Background => {
                "Time from posting to reply within the sample. Completed tasks can overlap."
            }
        }
    }

    fn details(self, cost: &Cost) -> String {
        let total = duration(cost.total);
        let longest = duration(cost.longest);
        let cpu = match self {
            Self::Run => format!(
                "   ·   {} CPU",
                cost.cpu.map_or_else(|| "unknown".into(), duration)
            ),
            _ => String::new(),
        };
        let unit = match self {
            Self::Run => "call",
            Self::Card => "draw step",
            Self::Background => "task",
        };
        let plural = if cost.calls == 1 { "" } else { "s" };
        format!(
            "{total} total{cpu}   ·   {longest} longest   ·   {} {unit}{plural}",
            cost.calls
        )
    }
}

fn duration(ms: f64) -> String {
    if ms == 0. {
        "0 ms".into()
    } else if ms < 0.01 {
        "<0.01 ms".into()
    } else if ms < 10. {
        format!("{ms:.2} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

fn share(cost: &Cost, total: f64) -> String {
    if total == 0. {
        return "—".into();
    }
    let percent = 100. * cost.total / total;
    if percent > 0. && percent < 1. {
        "<1%".into()
    } else {
        format!("{percent:.0}%")
    }
}

impl Editor {
    fn cost_paths(&self) -> HashMap<String, String> {
        let snapshot = &self.worker.snapshot;
        let mut paths = HashMap::new();
        for id in snapshot.interfaces.keys() {
            let Some(place) = self.place_of(id) else {
                continue;
            };
            let name = match place {
                Place::Node(node) => node
                    .name
                    .as_deref()
                    .unwrap_or_else(|| self.worker.title(snapshot, node)),
                Place::Group(group) => &group.name,
                Place::Inlet(_) => "Inputs",
                Place::Outlet(_) => "Outputs",
            };
            let mut path = vec![name];
            let mut home = snapshot.routes.home(id);
            while let Some(group) = home.and_then(|id| snapshot.graph.group(id)) {
                path.push(&group.name);
                home = snapshot.routes.home(&group.id);
            }
            path.reverse();
            paths.insert(id.clone(), path.join("  ›  "));
        }
        paths
    }

    pub(super) fn find_slow(&mut self, cx: &mut Context<Self>) {
        let paths = self.cost_paths();
        let Some(session) = self.worker.owner.start() else {
            self.say(
                None,
                "Gemma is already measuring this editor.".to_owned(),
                cx,
            );
            return;
        };
        self.hands_off(cx);
        self.held_key = Default::default();
        let session = Arc::new(Mutex::new(Some(session)));
        let current = Arc::downgrade(&session);
        let timer = cx.background_executor().timer(WINDOW);
        let recording = cx.background_spawn(async move {
            timer.await;
            let session = current.upgrade()?.lock().unwrap().take()?;
            Some(Sample::of(session.finish()))
        });
        let watching = cx.spawn(async move |this, cx| {
            let Some(sample) = recording.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                let current = this.cost_paths();
                let Some(costs) = this.costs.as_mut() else {
                    return;
                };
                costs.paths.extend(current);
                let mut names = HashSet::new();
                let mut repeated = HashSet::new();
                for path in costs.paths.values() {
                    if !names.insert(path) {
                        repeated.insert(path.clone());
                    }
                }
                for (id, path) in &mut costs.paths {
                    if repeated.contains(path) {
                        path.push_str(&format!("  ·  {id}"));
                    }
                }
                if sample.runs.nodes.is_empty() {
                    costs.track = if sample.background.nodes.is_empty() {
                        Track::Card
                    } else {
                        Track::Background
                    };
                }
                costs.sample = Some(sample);
                costs.watching = None;
                cx.notify();
            });
        });
        self.costs = Some(Box::new(Costs {
            paths,
            watching: Some(Watching {
                _session: session,
                _task: watching,
            }),
            sample: None,
            track: Track::Run,
            rank: 0,
            previous: None,
        }));
        cx.notify();
    }

    pub(in crate::editor) fn visiting_cost(&self) -> bool {
        self.costs
            .as_ref()
            .is_some_and(|costs| costs.previous.is_some())
    }

    fn visit_cost(&mut self, track: Track, rank: usize, window: &mut Window) {
        self.settle_view();
        let Some(costs) = self.costs.as_mut() else {
            return;
        };
        let Some(sample) = &costs.sample else { return };
        let Some((id, _)) = track.ranking(sample).nodes.get(rank) else {
            return;
        };
        costs.track = track;
        costs.rank = rank;
        let id = id.clone();
        if self.place_of(&id).is_none() {
            return;
        }
        self.costs
            .as_mut()
            .unwrap()
            .previous
            .get_or_insert_with(|| Previous {
                camera: self.camera,
                levels: self.levels.clone(),
                viewport: self.viewport.clone(),
                selected: std::mem::take(&mut self.selected),
                wire: self.selected_wire.take(),
            });
        let view = window.viewport_size();
        let home = self.worker.snapshot.routes.home(&id).map(str::to_owned);
        self.open_canvas(home.as_deref(), view);
        self.selected.clear();
        let Some(card) = self.card_extent(&id) else {
            return;
        };

        let mut area = clear_area(view);
        area.size.height = (area.size.height - px(108.)).max(px(1.));
        let goal = Camera::framing(card, area, 1.25);
        let from = self.camera;
        self.settle_view();
        self.dive(Some(from), goal);
    }

    fn back_from_cost(&mut self) {
        let Some(old) = self.costs.as_mut().and_then(|costs| costs.previous.take()) else {
            return;
        };
        if let Some(view) = old.viewport.size() {
            self.open_canvas(old.levels.groups().next_back(), view);
        }
        let from = self.camera;
        self.levels = old.levels;
        self.viewport = old.viewport;
        self.dive(Some(from), old.camera);
        self.check_levels();
        let exists = |id: &str| self.place_of(id).is_some() && self.here(id);
        let selected = old.selected.into_iter().filter(|id| exists(id)).collect();
        self.selected_wire = old.wire.filter(|wire| {
            exists(&wire.from.node)
                && exists(&wire.to.node)
                && self.worker.snapshot.graph.connections.contains(wire)
        });
        self.selected = selected;
    }

    pub(in crate::editor) fn end_cost_results(&mut self) {
        if self
            .costs
            .as_ref()
            .is_some_and(|costs| costs.sample.is_some())
        {
            self.close_costs();
            self.settle_view();
        }
    }

    pub(in crate::editor) fn close_costs(&mut self) {
        self.back_from_cost();
        self.costs = None;
    }

    fn cost_marks(&self, costs: &Costs, ranking: &Ranking, cx: &Context<Self>) -> Vec<Div> {
        let mut shown = HashSet::new();
        let mut marks = vec![];
        let track = costs.track;
        let nodes = ranking.nodes.iter().enumerate();
        let nodes = nodes.clone().skip(costs.rank).take(1).chain(nodes);
        for (rank, (id, cost)) in nodes {
            if marks.len() == MARKS.len() {
                break;
            }
            if self.place_of(id).is_none() {
                continue;
            }
            let holder = self.holder(id);
            if !self.here(holder) || !shown.insert(holder) {
                continue;
            }
            let Some(extent) = self.card_extent(holder) else {
                continue;
            };
            let bounds = self.seat(extent).dilate(px(5.));
            let color = MARKS.get(rank).copied().unwrap_or(CREAM);
            let part = share(cost, ranking.total);
            let label = if holder == id {
                part
            } else {
                format!(
                    "{part}   {}",
                    costs
                        .paths
                        .get(id)
                        .unwrap_or(id)
                        .rsplit("  ›  ")
                        .next()
                        .unwrap_or(id)
                )
            };
            let visit = move |this: &mut Self,
                              _: &MouseDownEvent,
                              window: &mut Window,
                              cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.visit_cost(track, rank, window);
                cx.notify();
            };
            let badge = row()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(visit))
                .absolute()
                .top(px(-14.))
                .right(px(-2.))
                .h(px(28.))
                .max_w(px(190.))
                .px(px(12.))
                .rounded_full()
                .bg(rgb(color))
                .border_2()
                .border_color(rgb(INK))
                .text_color(rgb(INK))
                .child(one_line(bold(label, 13.)));
            let outline = div()
                .absolute()
                .left(bounds.left())
                .top(bounds.top())
                .w(bounds.size.width)
                .h(bounds.size.height)
                .cursor_pointer()
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_2()
                        .border_color(rgb(color))
                        .rounded(px(12.)),
                )
                .child(badge)
                .on_mouse_down(MouseButton::Left, cx.listener(visit));
            marks.push(outline);
        }
        marks
    }

    fn cost_results(&self, costs: &Costs, sample: &Sample, cx: &Context<Self>) -> Div {
        let track = costs.track;
        let ranking = track.ranking(sample);
        let rank = costs.rank;
        let count = ranking.nodes.len();
        let tabs = [Track::Run, Track::Card, Track::Background]
            .into_iter()
            .filter_map(|kind| {
                let values = kind.ranking(sample);
                if values.nodes.is_empty() {
                    return None;
                }
                let label = format!("{}  {}", kind.name(), duration(values.total));
                Some(
                    button(
                        label,
                        if track == kind { YELLOW } else { CREASE },
                        cx,
                        move |this: &mut Self, _, _| {
                            this.back_from_cost();
                            if let Some(costs) = &mut this.costs {
                                costs.track = kind;
                                costs.rank = 0;
                            }
                        },
                    )
                    .relative()
                    .child(tipped(
                        div().absolute().inset_0(),
                        kind.name().into(),
                        kind.hint(),
                    )),
                )
            });
        let close = cross(INK, cx, |this: &mut Self, _, _| this.close_costs());
        let header = row()
            .flex_wrap()
            .gap(px(5.))
            .children(tabs)
            .child(div().flex_1())
            .child(close);
        let mut body = slip().gap(px(7.)).px(px(14.)).py(px(11.)).child(header);
        if let Some((id, cost)) = ranking.nodes.get(rank) {
            let path = costs.paths.get(id).unwrap_or(id);
            let gone = self.place_of(id).is_none();
            let title = format!("{}   {}", share(cost, ranking.total), path);
            let title_width = title.chars().count();
            let name = match gone {
                true => {
                    one_line(bold(format!("Removed   ·   {title}"), 15.)).text_color(rgb(FADED))
                }
                false => row()
                    .relative()
                    .min_w_0()
                    .rounded(px(6.))
                    .px(px(6.))
                    .h(px(30.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(CREASE)))
                    .child(symbol("search.svg", px(14.), INK))
                    .gap(px(7.))
                    .child(one_line(bold(title, 15.)))
                    .when(title_width > 28 && costs.previous.is_none(), |s| {
                        s.child(tipped(div().absolute().inset_0(), "node cost".into(), path))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.visit_cost(track, rank, window);
                            cx.notify();
                        }),
                    ),
            };
            let arrow = |icon, next| {
                icon_button(icon, 12., INK, cx, move |this: &mut Self, window, _| {
                    this.visit_cost(track, next, window)
                })
            };
            let focus = row()
                .gap(px(4.))
                .child(name)
                .child(div().flex_1())
                .when(costs.previous.is_some(), |s| {
                    s.child(quiet_button("Back", cx, |this: &mut Self, _, _| {
                        this.back_from_cost()
                    }))
                })
                .when(count > 1, |s| {
                    s.child(arrow("up.svg", (rank + count - 1) % count))
                        .child(bold(format!("{} / {count}", rank + 1), 12.).flex_none())
                        .child(arrow("down.svg", (rank + 1) % count))
                });
            body = body
                .child(focus)
                .child(bold(track.details(cost), 13.).pl(px(6.)));
        } else {
            body = body.child(said("No local node work measured"));
        }
        let note = format!(
            "{:.1} s   ·   {} other JS   ·   GPU, decoder and remote work unknown",
            sample.seconds,
            duration(sample.unassigned)
        );
        body.child(said(note).pl(px(6.)).text_size(px(12.)))
    }

    pub(super) fn show_costs(&self, view: gpui::Size<Pixels>, cx: &Context<Self>) -> Option<Div> {
        let costs = self.costs.as_ref()?;
        let mut overlay = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.close_costs();
                cx.notify();
            }));
        let content = if let Some(sample) = &costs.sample {
            overlay = overlay.children(self.cost_marks(costs, costs.track.ranking(sample), cx));
            self.cost_results(costs, sample, cx)
                .w((view.width - px(32.)).min(px(590.)))
        } else {
            let close = cross(INK, cx, |this: &mut Self, _, _| this.close_costs());
            slip().p(px(14.)).child(
                row()
                    .gap(px(12.))
                    .child(dot(ORANGE))
                    .child(bold("Measuring nodes for 5 seconds…", 14.))
                    .child(close),
            )
        };
        let content = content.on_any_mouse_down(|_, _, cx| cx.stop_propagation());
        let place = row()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(16.))
            .justify_center()
            .child(content);
        Some(overlay.child(place))
    }
}
