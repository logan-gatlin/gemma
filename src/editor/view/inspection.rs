use super::{costs::Costs, origin::Trace, *};
use crate::editor::{groups::Levels, workspace::Viewport};

pub(in crate::editor) struct Inspection {
    pub(super) study: Study,
    previous: Option<Previous>,
}

pub(super) enum Study {
    Find(Box<super::find::Find>),
    Costs(Costs),
    Comparing { _task: gpui::Task<()> },
    Comparison(Box<super::comparison::Comparison>),
    Tracing { _task: gpui::Task<()> },
    Trace(Trace),
}

struct Previous {
    camera: Camera,
    levels: Levels,
    viewport: Viewport,
    selected: HashSet<String>,
    wire: Option<Connection>,
}

pub(super) fn distinguish(paths: &mut HashMap<String, String>) {
    let mut names = HashSet::new();
    let repeated: HashSet<_> = paths
        .values()
        .filter(|path| !names.insert(*path))
        .cloned()
        .collect();
    for (id, path) in paths {
        if repeated.contains(path) {
            path.push_str(&format!("  ·  {id}"));
        }
    }
}

impl Editor {
    pub(super) fn inspection_paths(&self) -> HashMap<String, String> {
        self.card_paths(true)
    }

    pub(super) fn card_paths(&self, distinguish_groups: bool) -> HashMap<String, String> {
        let snapshot = &self.worker.snapshot;
        let mut names = HashSet::new();
        let repeated: HashSet<_> = snapshot
            .graph
            .groups
            .iter()
            .filter(|group| distinguish_groups && !names.insert(&group.name))
            .map(|group| &group.name)
            .collect();
        let titles: HashMap<_, _> = snapshot
            .graph
            .groups
            .iter()
            .map(|group| {
                let title = if repeated.contains(&group.name) {
                    format!("{} ({})", group.name, group.id)
                } else {
                    group.name.clone()
                };
                (group.id.as_str(), title)
            })
            .collect();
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
                Place::Group(_) => &titles[id.as_str()],
                Place::Inlet(_) => "Inputs",
                Place::Outlet(_) => "Outputs",
            };
            let mut path = vec![name];
            let mut home = snapshot.routes.home(id);
            while let Some(group) = home {
                path.push(titles[group].as_str());
                home = snapshot.routes.home(group);
            }
            path.reverse();
            paths.insert(id.clone(), path.join("  ›  "));
        }
        paths
    }

    pub(super) fn inspect(&mut self, study: Study, cx: &mut Context<Self>) {
        self.hands_off(cx);
        self.held_key = Default::default();
        self.inspection = Some(Box::new(Inspection {
            study,
            previous: None,
        }));
        if self.compared_controls().is_some() {
            self.ask_faces();
        }
        cx.notify();
    }

    pub(in crate::editor) fn visiting(&self) -> bool {
        self.inspection
            .as_ref()
            .is_some_and(|inspection| inspection.previous.is_some())
    }

    pub(super) fn visit_card(
        &mut self,
        id: &str,
        view: gpui::Size<Pixels>,
        reserve: f32,
        frame: impl FnOnce(&Self, Bounds<Pixels>, Bounds<Pixels>) -> Camera,
    ) {
        self.settle_view();
        if self.place_of(id).is_none() {
            return;
        }
        self.inspection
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
        let home = self.worker.snapshot.routes.home(id).map(str::to_owned);
        self.open_canvas(home.as_deref(), view);
        self.selected.clear();
        let Some(card) = self.card_extent(id) else {
            return;
        };

        let mut area = clear_area(view);
        area.size.height = (area.size.height - px(reserve)).max(px(1.));
        let goal = frame(self, card, area);
        let from = self.camera;
        self.settle_view();
        self.dive(Some(from), goal);
    }

    pub(super) fn back_from_visit(&mut self) {
        let Some(old) = self
            .inspection
            .as_mut()
            .and_then(|inspection| inspection.previous.take())
        else {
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

    pub(in crate::editor) fn end_inspection(&mut self) {
        if let Some(inspection) = &mut self.inspection {
            match &mut inspection.study {
                Study::Find(find) if inspection.previous.is_none() => {
                    find.stale = true;
                    return;
                }
                Study::Costs(costs) if costs.sample.is_none() => return,
                _ => {}
            }
            self.close_inspection();
            self.settle_view();
        }
    }

    pub(in crate::editor) fn close_inspection(&mut self) {
        self.back_from_visit();
        let compared = self.compared_controls().is_some();
        self.inspection = None;
        if compared {
            self.ask_faces();
        }
    }

    pub(super) fn show_inspection(
        &mut self,
        view: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let mut inspection = self.inspection.take()?;
        if let Study::Comparison(comparison) = &mut inspection.study {
            let canvas = comparison.show(self, window, cx);
            self.inspection = Some(inspection);
            return Some(canvas);
        }
        let overlay = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .when(!matches!(inspection.study, Study::Find(_)), |s| {
                s.on_any_mouse_down(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.close_inspection();
                    cx.notify();
                }))
            });
        let (overlay, content) = match &mut inspection.study {
            Study::Comparison(_) => unreachable!(),
            Study::Find(find) => self.show_find(find, overlay, view, window, cx),
            Study::Comparing { .. } => (overlay, slip().p(px(12.)).child(bold("Comparing…", 14.))),
            Study::Costs(costs) => self.show_costs(costs, overlay, view, cx),
            Study::Tracing { .. } => (
                overlay,
                slip().p(px(12.)).child(bold("Tracing value…", 14.)),
            ),
            Study::Trace(trace) => self.show_trace(trace, overlay, view, window, cx),
        };
        let searching = matches!(inspection.study, Study::Find(_)) && inspection.previous.is_none();
        self.inspection = Some(inspection);
        let content = content.on_any_mouse_down(|_, _, cx| cx.stop_propagation());
        let place = row()
            .absolute()
            .left_0()
            .right_0()
            .when(searching, |s| s.top(px(BAR + 24.)))
            .when(!searching, |s| s.bottom(px(16.)))
            .justify_center()
            .child(content);
        Some(overlay.child(place))
    }
}
