use super::{Aside, Cards, Changes, History, State, Trip, View, Way};
use crate::editor::{
    catalog::{Rewrite, node_at},
    files::BUSY,
    *,
};

pub(in crate::editor) struct Landing {
    trip: Trip,
    changes: Changes,
    left: Vec<Option<String>>,
}

pub(in crate::editor) struct Former(Option<State>);

impl Editor {
    fn with_history<T>(
        &mut self,
        moving: Option<&GroupMove>,
        act: impl FnOnce(&mut History, &View) -> T,
    ) -> T {
        let mut history = std::mem::take(&mut self.history);
        let held = match &self.drag {
            Some(Drag::Move(group)) => Some(group),
            _ => None,
        };
        let view = View {
            worker: &self.worker,
            positions: &self.positions,
            placed: &self.placed,
            order: &self.order,
            closed: &self.controls.closed,
            film: self.lasting,
            panel: &self.panel,
            moving: moving.or(held),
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

    pub(in crate::editor) fn end_drag(&mut self) -> Option<Drag> {
        let drag = self.drag.take()?;
        match &drag {
            Drag::Move(group) => self.record_move(group),
            Drag::Control(_) => _ = self.worker.begin_step(),
            _ => {}
        }
        Some(drag)
    }

    pub(in crate::editor) fn record_move(&mut self, group: &GroupMove) {
        let mut cards = group.origins.iter();
        if self.hand.take().is_none()
            && cards.any(|(id, from)| self.positions.get(id).is_some_and(|at| at != from))
        {
            self.record_step("move", Some(group));
        }
    }

    pub(in crate::editor) fn record_step(
        &mut self,
        name: &'static str,
        moving: Option<&GroupMove>,
    ) {
        let step = self.worker.begin_step();
        self.with_history(moving, |history, view| {
            let before = history.state(view);
            history.record(step, name, before);
        });
    }

    pub(in crate::editor) fn record_edit(
        &mut self,
        next: &worker::Snapshot,
        code: Option<&Rewrite>,
    ) {
        self.with_history(None, |history, view| history.record_edit(next, code, view));
    }

    pub(in crate::editor) fn record_title(&mut self, from: String, to: String) {
        let step = self.worker.begin_step();
        let aside = Aside {
            title: Some([to, from]),
            ..Aside::default()
        };
        self.with_history(None, |history, view| {
            let before = history.state(view);
            history.record_with(step, "rename project", before, aside);
        });
    }

    pub(in crate::editor) fn before_file(&mut self) -> Former {
        let kept = !self.worker.never_loaded() && self.film.is_none();
        Former(kept.then(|| self.with_history(None, |history, view| history.state(view))))
    }

    pub(in crate::editor) fn record_file(&mut self, before: Former) {
        let step = self.worker.begin_step();
        self.with_history(None, |history, view| match before.0 {
            None => history.clear(),
            Some(before) if before.same(&history.state(view)) => {}
            Some(before) => history.record(step, "change of the file", before),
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
                Drag::Create { .. } | Drag::Marquee { .. } | Drag::Wire { .. } | Drag::Jack { .. }
            )
        );
        if unfinished || self.wire_source.is_some() {
            self.cancel_wire();
            self.drag = None;
            return;
        }
        self.release_button(cx);
        self.commit_entry();
        if !matches!(self.drag, Some(Drag::Pan { .. })) {
            self.end_drag();
        }
        self.worker.queue(Edit::Travel(way, None));
    }

    pub(in crate::editor) fn depart(&mut self, cx: &mut Context<Self>) {
        self.worker.holds = self.files.renaming();
        while let Some(way) = self.worker.departs() {
            let goal = self.with_history(None, |history, view| {
                let now = history.state(view);
                history.depart(way, now)
            });
            if let Some([from, to]) = self.history.renames() {
                let busy = self.files.running.is_some();
                self.history.arrive(!busy, None);
                self.worker.send_to(None);
                if busy {
                    return self.refuse(BUSY);
                }
                if self.file().map(projects::title) == Some(from) {
                    return self.rename_file(to, false, cx);
                }
                continue;
            }
            let found = goal.is_some();
            self.worker.send_to(goal);
            if found {
                return;
            }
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
        Some(Landing {
            trip,
            changes,
            left,
        })
    }

    pub(in crate::editor) fn place_trip(&mut self, landing: &Landing) {
        let known = &self.worker.snapshot.interfaces;
        let cards = Cards {
            positions: &mut self.positions,
            placed: &mut self.placed,
            order: &mut self.order,
            closed: &mut self.controls.closed,
            film: &mut self.lasting,
            panel: &mut self.panel,
        };
        landing.trip.place(known, self.history.origin, cards);
        let changes = &landing.changes;
        let changed = |id: &String| changes.cards.contains(id) || !known.contains_key(id);
        let held = match &self.drag {
            Some(Drag::Control(drag)) => changed(&drag.gesture.target().node),
            Some(Drag::Move(group)) => group.origins.keys().any(changed),
            _ => false,
        };
        if held {
            self.drag = None;
        }
        let controls = &mut self.controls;
        let entry = controls.entry.as_ref();
        if entry.is_some_and(|entry| changed(&entry.target.target().node)) {
            controls.entry = None;
        }
    }

    pub(in crate::editor) fn show_trip(&mut self, landing: Landing, cx: &mut Context<Self>) {
        if landing.trip.from.film != landing.trip.to.film {
            self.say(
                None,
                format!("Films last {} s again.", self.film_length()),
                cx,
            );
        }
        if self.panel_up() {
            let shows = |id: &str, key: &str| {
                let mut controls = self.panel.controls().filter(|control| control.node == id);
                let display = self.worker.previews.displays.get(id);
                let part = |of: &str| display.and_then(|display| display.control(of));
                controls.any(|control| {
                    let mut sets = part(&control.key).into_iter().flat_map(|part| &part.sets);
                    sets.any(|set| set == key)
                })
            };
            if landing.trip.shown_on(shows) {
                return;
            }
            self.turn_panel(cx);
        } else if landing.trip.rearranged() {
            return self.turn_panel(cx);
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
        match landing.trip.aside.camera {
            Some([from, to]) if from == self.destination() => self.move_view(to),
            _ => self.look_at(if cards.is_empty() { &ends } else { &cards }),
        }
        if !cards.is_empty() {
            self.selected_wire = None;
            self.selected = cards;
        }
    }
}
