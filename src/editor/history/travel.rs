use super::{Aside, Cards, Changes, History, State, Trip, View, Way};
use crate::editor::{
    catalog::{Rewrite, node_at},
    files::BUSY,
    *,
};

const SHARES: &str = "Another project in its folder is open.";

pub(in crate::editor) struct Landing {
    trip: Trip,
    changes: Changes,
    passed: HashSet<String>,
    left: Vec<Option<String>>,
}

pub(in crate::editor) struct Former(Option<State>);

impl Former {
    pub fn stands(&self) -> bool {
        self.0.is_some()
    }
}

impl Editor {
    fn with_history<T>(&mut self, act: impl FnOnce(&mut History, &View) -> T) -> T {
        let mut history = std::mem::take(&mut self.history);
        let view = View {
            worker: &self.worker,
            positions: &self.positions,
            order: &self.order,
            plugs: &self.controls.plugs,
            film: self.lasting,
        };
        let result = act(&mut history, &view);
        self.history = history;
        result
    }

    pub(in crate::editor) fn begin_step(&mut self) {
        if !matches!(self.drag, Some(Drag::Control(_))) {
            self.worker.begin_step();
        }
    }

    pub(in crate::editor) fn end_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Move(carry)) => self.land(&carry),
            Some(Drag::Create { .. }) => self.dock(None),
            Some(Drag::Control(drag)) => {
                self.drop_control(*drag);
                self.worker.begin_step();
                if self.settle_drags() {
                    let layout = self.layout();
                    self.worker.save_workspace(layout);
                }
            }
            _ => {}
        }
    }

    pub(in crate::editor) fn record_step(&mut self, name: &'static str) {
        let step = self.worker.begin_step();
        self.with_history(|history, view| {
            let before = history.state(view);
            history.record(step, name, before);
        });
    }

    pub(in crate::editor) fn record_edit(&mut self, edit: &Edited) {
        self.with_history(|history, view| history.record_edit(edit, view));
    }

    pub(in crate::editor) fn record_title(&mut self, from: String, to: String) {
        let step = self.worker.begin_step();
        let aside = Aside {
            title: Some([to, from]),
            ..Aside::default()
        };
        self.with_history(|history, view| {
            let before = history.state(view);
            history.record_with(step, "rename", before, aside);
        });
    }

    pub(in crate::editor) fn before_file(&mut self) -> Former {
        let kept = !self.worker.never_loaded() && self.film.is_none();
        Former(kept.then(|| self.with_history(|history, view| history.state(view))))
    }

    pub(in crate::editor) fn record_file(&mut self, before: Former) {
        let step = self.worker.begin_step();
        self.with_history(|history, view| match before.0 {
            None => history.clear(),
            Some(before) if before.same(&history.state(view)) => {}
            Some(before) => history.record(step, "file change", before),
        });
    }

    pub(in crate::editor) fn history_key(
        &mut self,
        stroke: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(way) = Way::of(stroke) else {
            return false;
        };
        if !(self.held_key.repeats && self.worker.will_travel()) {
            self.travel(way, cx);
        }
        true
    }

    pub(in crate::editor) fn travel(&mut self, way: Way, cx: &mut Context<Self>) {
        let unfinished = matches!(
            self.drag,
            Some(
                Drag::Create { .. }
                    | Drag::Swap(..)
                    | Drag::Marquee { .. }
                    | Drag::Wire { .. }
                    | Drag::Jack { .. }
            )
        );
        if unfinished || self.wire_source.is_some() {
            self.dock(None);
            self.cancel_wire();
            self.drag = None;
            return;
        }
        self.drop_held(cx);
        self.commit_entry();
        if !matches!(self.drag, Some(Drag::Pan { .. })) {
            self.end_drag();
        }
        self.worker.queue(Edit::Travel(way, None));
    }

    pub(in crate::editor) fn depart(&mut self, cx: &mut Context<Self>) {
        self.worker.holds = self.files.renaming();
        while let Some(way) = self.worker.departs() {
            let goal = self.with_history(|history, view| {
                let now = history.state(view);
                history.depart(way, now)
            });
            if let Some([from, to]) = self.history.renames() {
                let ours = |file: &&std::path::Path| projects::title(file) == from;
                let refusal = match self.file().filter(ours) {
                    Some(_) if self.files.running.is_some() => Some(BUSY),
                    Some(file) if !tabs::may_rename(file, cx) => Some(SHARES),
                    _ => None,
                };
                self.history.arrive(refusal.is_none(), None);
                self.worker.send_to(None);
                if let Some(refusal) = refusal {
                    return self.refuse(refusal);
                }
                if self.file().map(projects::title) == Some(from) {
                    return self.rename_file(to, None, cx);
                }
                continue;
            }
            let Some(mut goal) = goal else {
                self.worker.send_to(None);
                continue;
            };
            while let Some(way) = self.worker.departs_next()
                && let Some(further) = self.history.goes_on(way)
            {
                self.worker.joins_next();
                goal = further;
            }
            return self.worker.send_to(Some(goal));
        }
    }

    pub(in crate::editor) fn arrive(
        &mut self,
        there: bool,
        code: Option<&Rewrite>,
    ) -> Option<Landing> {
        let trip = self.history.arrive(there, code)?;
        let mut changes = trip.changes();
        let now = &self.worker.snapshot;
        let kind = code.and_then(|code| node_at(&self.worker.library, &now.project, &code.path));
        if let Some((kind, _)) = kind {
            let nodes = now.graph.nodes.iter().filter(|node| node.kind == *kind);
            let nodes = nodes.filter(|node| !changes.gone.contains(&node.id));
            changes.cards.extend(nodes.map(|node| node.id.clone()));
        }
        let routes = &self.worker.snapshot.routes;
        let left = changes.gone.iter();
        let left = left.map(|id| routes.home(id).map(str::to_owned)).collect();
        let passed = trip.hops().skip(1).flat_map(|trip| trip.changes().cards);
        Some(Landing {
            passed: passed.collect(),
            trip,
            changes,
            left,
        })
    }

    pub(in crate::editor) fn place_trip(&mut self, landing: &Landing) {
        let known = &self.worker.snapshot.interfaces;
        let cards = Cards {
            positions: &mut self.positions,
            order: &mut self.order,
            plugs: &mut self.controls.plugs,
            film: &mut self.lasting,
        };
        landing.trip.place(known, cards);
        let positions = &self.positions;
        self.crowd
            .retain(|id, seat| seat.read() && positions.contains_key(id));
        for id in positions.keys() {
            let seat = self.crowd.entry(id.clone());
            seat.or_insert(Placement::Given);
        }
        let (last, passed) = (&landing.changes.cards, &landing.passed);
        let changed =
            |id: &String| last.contains(id) || passed.contains(id) || !known.contains_key(id);
        let held = match &self.drag {
            Some(Drag::Control(drag)) => changed(&drag.gesture.target().node),
            Some(Drag::Move(carry)) => carry.cards().any(changed),
            _ => false,
        };
        if held {
            self.drag = None;
        }
        let entry = self.controls.entry.as_ref();
        if entry.is_some_and(|entry| changed(&entry.target.target().node)) {
            self.controls.entry = None;
        }
    }

    pub(in crate::editor) fn show_trip(&mut self, landing: Landing, cx: &mut Context<Self>) {
        if landing.trip.start().from.film != landing.trip.to.film {
            self.say(
                None,
                format!(
                    "Films last {} s at {} fps again with shutter {}.",
                    self.film_length(),
                    self.exposure().fps.label(),
                    self.exposure().label()
                ),
                cx,
            );
        }
        let Changes {
            cards,
            ends,
            renamed,
            ..
        } = landing.changes;
        let outside = landing
            .trip
            .turns(|id, key| self.door_to(id, key).is_some());
        let [cards, ends] = [cards, ends].map(|ids| -> HashSet<String> {
            if outside {
                ids.iter().map(|id| self.holder(id).to_owned()).collect()
            } else {
                ids
            }
        });
        let routes = &self.worker.snapshot.routes;
        let graph = &self.worker.snapshot.graph;
        let canvas = |id: &String| routes.home(id).map(str::to_owned);
        let there = |id: &Option<String>| id.as_ref().is_none_or(|id| graph.group(id).is_some());
        let mut canvases: Vec<_> = cards.iter().map(canvas).collect();
        canvases.extend(landing.left.into_iter().filter(there));
        if canvases.is_empty() {
            canvases.extend(ends.iter().map(canvas));
        }
        let depth = |id: &Option<String>| {
            let around = std::iter::successors(id.as_deref(), |group| routes.home(group));
            around.count()
        };
        let open = self.open_group().map(str::to_owned);
        let named = self.levels.groups().any(|group| renamed.contains(group));
        let seen = named || canvases.contains(&open);
        let nearest = canvases
            .into_iter()
            .min_by_key(|id| (depth(id), id.clone()));
        if let Some(group) = nearest.filter(|_| !seen)
            && let Some(view) = self.viewport.size()
        {
            self.open_canvas(group.as_deref(), view);
        }
        let here = |ids: HashSet<String>| -> HashSet<String> {
            ids.into_iter().filter(|id| self.here(id)).collect()
        };
        let (cards, ends) = (here(cards), here(ends));
        match landing.trip.camera() {
            Some([from, to]) if from == self.destination() => self.move_view(to),
            _ => self.look_at(if cards.is_empty() { &ends } else { &cards }),
        }
        if !cards.is_empty() {
            self.selected_wire = None;
            self.selected = cards;
        }
    }
}
