use super::{
    inspection::Study,
    marks::{Pose, Sheet},
    palette::{INK, PINK, SKY, YELLOW},
    *,
};
use crate::editor::{
    catalog::Kinds,
    compare::{
        Action as Back, Before, Change, Difference, Extras, Refresh, Restore, Review, compare,
        value,
    },
    hand::{Grasp, Side as Part, shown as label},
    motion::{MOVE, Slide},
    project_preview::Cards,
    stash::{Cast, Saved},
    workspace::Workspace,
};
use std::path::PathBuf;

pub(super) struct Comparison {
    title: String,
    warning: Option<String>,
    sides: [Side; 2],
    before: Workspace,
    extras: Extras,
    action: Result<Back, String>,
    changes: Vec<Difference>,
    marks: HashMap<String, Vec<usize>>,
    controls: HashMap<String, Marked>,
    sample: Arc<[String]>,
    root: Option<String>,
    home: Option<String>,
    camera: Option<Camera>,
    drag: Option<Pos>,
    focus: Option<usize>,
    earlier: bool,
    slide: Slide,
    pending: Option<gpui::Task<()>>,
}

struct Side {
    cast: Cast,
    paths: HashMap<String, String>,
    bounds: HashMap<String, Bounds<Pixels>>,
    order: Vec<String>,
    closed: Vec<Socket>,
    inputs: HashMap<Endpoint, (Endpoint, bool)>,
    slice: Option<Slice>,
}

struct Slice {
    home: Option<String>,
    world: Bounds<Pixels>,
    cards: Vec<(String, Bounds<Pixels>, bool)>,
    links: [Option<Rc<Sheet>>; 2],
}

fn color(change: &Change) -> u32 {
    match change {
        Change::Added => SKY,
        Change::Gone => PINK,
        _ => YELLOW,
    }
}

impl Side {
    fn new(workspace: Workspace, cards: Option<Cards>, editor: &mut Editor) -> Option<Self> {
        let snapshot = &editor.worker.snapshot;
        let mut kinds = Kinds {
            library: editor
                .worker
                .library
                .values()
                .map(|kind| (kind.stem.clone(), kind.clone()))
                .collect(),
            port_cap: snapshot.port_cap.clone(),
            project: snapshot.project.clone(),
            cards: None,
        };
        let order = workspace.layout.stack().to_vec();
        let inputs = workspace
            .graph
            .connections
            .iter()
            .map(|w| (w.to.clone(), (w.from.clone(), w.late)))
            .collect();
        let closed = workspace.layout.sockets();
        let mut faces = HashSet::new();
        if let Some(mut cards) = cards {
            faces.extend(cards.displays.keys().cloned());
            kinds.meet(&workspace.graph);
            let mut nodes = kinds.interfaces(&workspace.graph);
            nodes.extend(cards.interfaces.clone());
            let mut specs = workspace
                .graph
                .interfaces(&workspace.graph.routes().ok()?, &nodes);
            specs.extend(cards.interfaces);
            cards.interfaces = specs;
            kinds.cards = Some(Arc::new(cards));
        }
        let mut cast = Cast::sketch(workspace, kinds)?;
        cast.keep_faces(&faces);
        let mut paths = cast.play(editor, |editor| editor.inspection_paths())?;
        inspection::distinguish(&mut paths);
        Some(Self {
            cast,
            paths,
            order,
            closed,
            inputs,
            slice: None,
            bounds: HashMap::new(),
        })
    }

    fn measure(&mut self, editor: &mut Editor, window: &mut Window, cx: &mut Context<Editor>) {
        if !self.bounds.is_empty() {
            return;
        }
        self.cast.play(editor, |editor| {
            let layouts = editor.laid_out(
                &editor.worker.snapshot,
                &editor.worker.previews.displays,
                None,
            );
            editor.layouts.extend(layouts);
        });
        editor.measure_faces(&mut self.cast, window, cx);
        self.bounds = self
            .cast
            .cards()
            .map(|(id, card)| {
                (
                    id.clone(),
                    Bounds::new(self.cast.corner(id), card.bounds.size),
                )
            })
            .collect();
    }

    fn label(&self, id: &str, part: Part, key: &str) -> String {
        self.cast
            .snapshot()
            .interfaces
            .get(id)
            .map_or_else(|| key.to_owned(), |spec| label(spec, part, key))
    }

    fn source(&self, input: &Endpoint) -> String {
        let Some((from, late)) = self.inputs.get(input) else {
            return "disconnected".into();
        };
        let path = self.paths.get(&from.node).unwrap_or(&from.node);
        let port = self.label(&from.node, Part::Output, &from.port);
        let delay = if *late { " (delayed)" } else { "" };
        format!("{path} · {port}{delay}")
    }

    fn prepare(
        &mut self,
        other: &Side,
        home: Option<&str>,
        world: Bounds<Pixels>,
        window: &mut Window,
    ) {
        if self
            .slice
            .as_ref()
            .is_some_and(|s| s.world == world && s.home.as_deref() == home)
        {
            return;
        }
        let rooms: HashMap<_, _> = self.visible(home).collect();
        let alone = |id: &str| !other.bounds.contains_key(id) || other.home(id) != home;
        let cards = self
            .visible(home)
            .filter(|(_, b)| world.intersects(b))
            .map(|(id, b)| (id.to_owned(), b, alone(id)))
            .collect();
        let mut paths: [Vec<_>; 2] = Default::default();
        for (wire, ends) in self.cast.links(&rooms) {
            let a = rooms[wire.from.node.as_str()];
            let b = rooms[wire.to.node.as_str()];
            if !a.union(&b).dilate(px(180.)).intersects(&world) {
                continue;
            }
            let unique = alone(&wire.from.node)
                || alone(&wire.to.node)
                || !other
                    .inputs
                    .get(&wire.to)
                    .is_some_and(|(source, late)| source == &wire.from && *late == wire.late);
            let lane = Lane::between(ends[0].0, ends[1].0, a, b);
            paths[usize::from(unique)].push((ends, lane));
        }
        let mut paths = paths.into_iter().enumerate();
        let links = std::array::from_fn(|_| {
            let (index, paths) = paths.next().unwrap();
            if paths.is_empty() {
                return None;
            }
            let look = Look {
                selected: index == 1,
                ..Look::LIVE
            };
            Some(Rc::new(Sheet::drawn(window, |pen| {
                cables::string_with(paths.into_iter(), look, pen)
            })))
        });
        self.slice = Some(Slice {
            home: home.map(str::to_owned),
            world,
            cards,
            links,
        });
    }

    fn home(&self, id: &str) -> Option<&str> {
        self.cast.snapshot().routes.home(id)
    }

    fn visible(&self, home: Option<&str>) -> impl Iterator<Item = (&str, Bounds<Pixels>)> {
        self.order.iter().filter_map(move |id| {
            (self.home(id) == home).then_some((id.as_str(), *self.bounds.get(id)?))
        })
    }
}

impl Editor {
    pub(super) fn compare_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let current = self.worker.snapshot.project.clone();
        let now = self.capture(&self.worker.snapshot.graph);
        let library = self.worker.library.clone();
        let future = disk::read(cx.background_executor(), move || {
            Before::folder(path, &current, &now, &library)
        });
        self.start_comparison(async move { future.await.ok_or(disk::SILENT)? }, cx);
    }

    pub(super) fn review_group(&mut self, id: String, saved: Arc<Saved>, cx: &mut Context<Self>) {
        let snapshot = &self.worker.snapshot;
        let mut now = self.capture(&snapshot.graph);
        now.layout.exposure = self.exposure();
        let answer = self.worker.review(Review {
            now,
            interfaces: snapshot.interfaces.clone(),
            id,
            saved,
        });
        self.start_comparison(async move { answer.await.map_err(|_| disk::SILENT)? }, cx);
    }

    fn update_groups(&mut self, all: bool, cx: &mut Context<Self>) {
        let Some(state) = self.comparison() else {
            return;
        };
        let Some(update) = state.extras.update.take() else {
            return;
        };
        let (page, ids) = if all {
            let Some(batch) = update.others else { return };
            (batch.page, batch.ids)
        } else {
            if update.edited {
                return;
            }
            (state.before.clone(), vec![state.root.clone().unwrap()])
        };
        self.apply_update(update.original, update.saved, update.proof, page, ids, cx);
    }

    fn apply_update(
        &mut self,
        original: Workspace,
        saved: Arc<Saved>,
        proof: crate::editor::stash::Proof,
        page: Workspace,
        ids: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.close_inspection();
        let expected = self.worker.snapshot.graph.clone();
        let mut live = self.capture(&expected);
        live.layout.exposure = self.exposure();
        if original.graph != live.graph
            || original.layout != live.layout
            || original.brought != live.brought
        {
            self.say(None, "Compare again before updating.".to_owned(), cx);
            return;
        }
        self.worker.queue_apart(Edit::Refresh(Box::new(Refresh {
            expected,
            proof,
            saved,
            page,
            ids,
        })));
    }

    pub(super) fn compare_variant(&mut self, id: String, name: String, cx: &mut Context<Self>) {
        let snapshot = &self.worker.snapshot;
        let Some(spec) = snapshot.interfaces.get(&id) else {
            return;
        };
        let mut now = self.capture(&snapshot.graph);
        now.layout.exposure = self.exposure();
        let before = Before::variant(&now, &id, name, spec);
        self.start_comparison(async move { before }, cx);
    }

    pub(super) fn compare_past(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(before) = self.history.before(id, &self.worker.snapshot.project) {
            let project = self.worker.snapshot.project.clone();
            let future = disk::read(cx.background_executor(), move || before.imports(&project));
            self.start_comparison(async move { future.await.ok_or(disk::SILENT)? }, cx);
        }
    }

    fn start_comparison(
        &mut self,
        read: impl Future<Output = Result<Before, String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |this, cx| {
            let mut before = read.await;
            let mut pending = None;
            if let Ok(old) = &mut before
                && old.cards.is_none()
            {
                let Ok(answer) =
                    this.read_with(cx, |this, _| this.worker.comparison(old.preview_graph()))
                else {
                    return;
                };
                let timer = cx.background_executor().timer(Duration::from_millis(420));
                match futures::future::select(answer, timer).await {
                    futures::future::Either::Left((cards, _)) => old.cards = cards.ok(),
                    futures::future::Either::Right((_, answer)) => pending = Some(answer),
                }
            }
            let _ = this.update(cx, |this, cx| {
                let result = before.and_then(|before| Comparison::new(before, this));
                match result {
                    Ok(mut state) => {
                        state.pending = pending.map(|answer| {
                            cx.spawn(async move |this, cx| {
                                let Ok(cards) = answer.await else {
                                    return;
                                };
                                let _ = this.update(cx, |editor, cx| {
                                    let Some(state) = editor.comparison() else {
                                        return;
                                    };
                                    let page = state.before.clone();
                                    if let Some(side) = Side::new(page, Some(cards), editor)
                                        && let Some(state) = editor.comparison()
                                    {
                                        state.sides[0] = side;
                                        state.sides[1].slice = None;
                                        state.camera = None;
                                        cx.notify();
                                    }
                                });
                            })
                        });
                        this.inspect(Study::Comparison(Box::new(state)), cx)
                    }
                    Err(reason) => {
                        this.close_inspection();
                        this.say(None, reason, cx);
                    }
                }
            });
        });
        self.inspect(Study::Comparing { _task: task }, cx);
    }

    fn comparison(&mut self) -> Option<&mut Comparison> {
        match &mut self.inspection.as_mut()?.study {
            Study::Comparison(state) => Some(state),
            _ => None,
        }
    }

    pub(in crate::editor) fn compared_controls(&self) -> Option<&HashMap<String, Marked>> {
        match &self.inspection.as_ref()?.study {
            Study::Comparison(state) => Some(&state.controls),
            _ => None,
        }
    }

    pub(super) fn comparison_view(&self) -> Option<Arc<[String]>> {
        let Study::Comparison(state) = &self.inspection.as_ref()?.study else {
            return None;
        };
        (!state.changes.is_empty() || state.root.is_some()).then(|| state.sample.clone())
    }

    fn restore_difference(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.comparison() else {
            return;
        };
        let Some(index) = state.focus else {
            return;
        };
        let Ok(action) = state.action.clone() else {
            return;
        };
        let id = state.changes[index].card.clone().unwrap_or_default();
        let before = state.before.layout.clone();
        if let Back::Partial(page, _) = action {
            if let Some(update) = state.extras.update.take() {
                self.apply_update(
                    update.original,
                    update.saved,
                    update.proof,
                    *page,
                    vec![],
                    cx,
                );
            }
            return;
        }
        self.close_inspection();
        match action {
            Back::Toggle(socket) => self.toggle_port(socket, cx),
            Back::Move(at) => {
                self.record_step("restore position");
                self.positions.insert(id, at);
                self.save_workspace(cx);
            }
            _ => {
                let expected = self.worker.snapshot.graph.clone();
                let layout = action.layout(&before, self.layout_of(&expected));
                self.worker.queue_apart(Edit::Restore(Box::new(Restore {
                    expected,
                    action,
                    layout,
                })));
            }
        }
    }

    fn focus_difference(&mut self, index: Option<usize>) {
        let Some(Study::Comparison(state)) = self.inspection.as_mut().map(|i| &mut i.study) else {
            return;
        };
        state.action = index.map_or_else(
            || Err(String::new()),
            |at| {
                let change = &state.changes[at];
                if change.change == Change::Ports
                    && let Some(update) = &state.extras.update
                    && let Some(id) = &change.card
                    && !state.extras.ambiguous.contains(id)
                    && let Some(page) = update.sockets(
                        &state.before,
                        state.sides[1].cast.snapshot(),
                        state.sides[0].cast.snapshot(),
                        id,
                    )
                {
                    return Ok(Back::Partial(Box::new(page), 0));
                }
                change.action(
                    &state.before,
                    state.sides[1].cast.snapshot(),
                    &state.extras,
                    &self.worker.library,
                )
            },
        );
        state.focus = index;
        state.camera = None;
        state.follow();
    }
}

impl Comparison {
    fn new(mut before: Before, editor: &mut Editor) -> Result<Self, String> {
        let mut now = editor.capture(&editor.worker.snapshot.graph);
        now.layout.exposure = editor.exposure();
        before.workspace.layout.complete(&before.workspace.graph);
        let mut changes = compare(&before.workspace, &now, &before.extras);
        let cards = Cards {
            kinds: BTreeMap::new(),
            interfaces: editor.worker.snapshot.interfaces.clone(),
            displays: editor.worker.previews.displays.clone(),
        };
        if let Some(update) = &before.extras.update {
            if now.graph != update.original.graph || now.layout != update.original.layout {
                return Err("The project changed. Compare again.".into());
            }
            for d in &mut changes {
                match d.change {
                    Change::Added => d.text = "Only here".into(),
                    Change::Gone => d.text = "Only in the saved group".into(),
                    _ => {}
                }
            }
        }
        let old = Side::new(before.workspace.clone(), before.cards, editor)
            .ok_or("Cannot lay out the other project.")?;
        let new = Side::new(now, Some(cards), editor).ok_or("Cannot lay out this project.")?;
        changes.sort_by_cached_key(|difference| {
            let id = difference.card.as_deref()?;
            let side = if new.cast.snapshot().interfaces.contains_key(id) {
                &new
            } else {
                &old
            };
            let mut path: Vec<_> = std::iter::successors(Some(id), |id| side.home(id))
                .map(str::to_owned)
                .collect();
            path.reverse();
            Some(path)
        });
        let mut marks: HashMap<String, Vec<usize>> = HashMap::new();
        let mut controls = HashMap::<String, Marked>::new();

        for (at, difference) in changes.iter_mut().enumerate() {
            let Some(id) = &difference.card else { continue };
            let endpoint = |port: &String| Endpoint {
                node: id.clone(),
                port: port.clone(),
            };
            let transition = |name: String, left: String, right: String| {
                let mut text = format!("{name}   {}", before.extras.transition(left, right));
                if before.extras.ambiguous.contains(id) {
                    text.push_str(" · Uncertain match");
                }
                text
            };
            if let Change::Closed { input, port } = &difference.change {
                let (kind, part) = if *input {
                    ("Input", Part::Input)
                } else {
                    ("Output", Part::Output)
                };
                let name = format!("{kind} {}", new.label(id, part, port));
                let socket = Socket {
                    endpoint: endpoint(port),
                    input: *input,
                };
                let [left, right] = [&old, &new].map(|side| {
                    if side.closed.contains(&socket) {
                        "closed".into()
                    } else {
                        "open".into()
                    }
                });
                difference.text = transition(name, left, right);
            } else if let Change::Cable(port, _) = &difference.change {
                let input = endpoint(port);
                let name = new.label(id, Part::Input, port);
                difference.text = transition(name, old.source(&input), new.source(&input));
            } else if let Change::Setting(key) = &difference.change {
                controls
                    .entry(id.clone())
                    .or_default()
                    .settings
                    .push(key.clone());
                let [left, right] = [&old, &new].map(|side| {
                    let snapshot = side.cast.snapshot();
                    let saved = snapshot.node(id).and_then(|node| node.config.get(key));
                    let control = snapshot
                        .interfaces
                        .get(id)
                        .and_then(|spec| spec.config.get(key));
                    value(saved.or(control))
                });
                if left != right
                    && !before.extras.ambiguous.contains(id)
                    && !before
                        .extras
                        .code
                        .contains(&old.cast.snapshot().node(id).unwrap().kind)
                {
                    let name = new.label(id, Part::Setting, key);
                    difference.text = transition(name, left, right);
                }
            }
            for side in [&old, &new] {
                if !side.cast.snapshot().interfaces.contains_key(id) {
                    continue;
                }
                let path = std::iter::successors(Some(id.as_str()), |id| side.home(id));
                for id in path {
                    let group = marks.entry(id.into()).or_default();
                    if group.last() != Some(&at) {
                        group.push(at);
                    }
                }
            }
        }
        Ok(Self {
            title: before.title,
            warning: before
                .extras
                .update
                .as_ref()
                .and_then(|update| update.warning(&editor.worker)),
            before: before.workspace,
            extras: before.extras,
            action: Err(String::new()),
            sides: [old, new],
            changes,
            marks,
            sample: controls.keys().cloned().collect(),
            controls,
            home: before.group.clone(),
            root: before.group,
            camera: None,
            drag: None,
            focus: None,
            earlier: false,
            slide: Slide::rest(false),
            pending: None,
        })
    }

    fn frame(&self, view: gpui::Size<Pixels>) -> Camera {
        let home = self.home.as_deref();
        let area = Bounds::from_corners(
            pos(64., 72.),
            point(view.width - px(64.), view.height - px(138.)),
        );
        let focused = self.focus.and_then(|at| self.changes[at].card.as_deref());
        let cards = self.sides.iter().flat_map(|s| s.visible(home));
        let mut bounds = cards
            .filter(|(id, _)| focused.is_none_or(|want| want == *id))
            .map(|(_, b)| b);
        let Some(first) = bounds.next() else {
            return Camera::default();
        };
        let all = bounds.fold(first, |a, b| a.union(&b));
        let camera = Camera::framing(
            all.dilate(px(36.)),
            area,
            if focused.is_some() { 1.22 } else { 1. },
        );
        if focused.is_none() && camera.scale() < 0.24 {
            let anchor = self
                .sides
                .iter()
                .flat_map(|s| s.visible(home))
                .filter_map(|(id, room)| Some((*self.marks.get(id)?.first()?, room)))
                .min_by_key(|(at, _)| *at)
                .map_or(first, |(_, room)| room);
            return Camera::framing(anchor, area, 0.5);
        }
        camera
    }

    fn side(&self, id: &str) -> &Side {
        let index = usize::from(!self.earlier);
        if self.sides[index].bounds.contains_key(id) {
            &self.sides[index]
        } else {
            &self.sides[1 - index]
        }
    }

    fn follow(&mut self) {
        let home = self
            .focus
            .and_then(|at| self.changes[at].card.as_deref())
            .map_or_else(
                || self.root.clone(),
                |id| self.side(id).home(id).map(str::to_owned),
            );
        if home != self.home {
            self.home = home;
            self.camera = None;
        }
    }

    fn flip(&mut self) {
        self.earlier = !self.earlier;
        self.follow();
        self.slide.show(self.earlier, MOVE, Instant::now());
    }

    fn toolbar(&self, view: gpui::Size<Pixels>, cx: &Context<Editor>) -> Div {
        let mut tools = row().gap(px(5.));
        let count = self.changes.len();
        let toggle = |before| {
            switch(
                match (self.extras.update.is_some(), before) {
                    (true, true) => "Saved",
                    (true, false) => "Here",
                    (false, true) => "Before",
                    (false, false) => "Now",
                },
                before == self.earlier,
                cx,
                move |this: &mut Editor, _, _| {
                    if let Some(state) = this.comparison()
                        && state.earlier != before
                    {
                        state.flip();
                    }
                },
            )
        };
        let step = |next| {
            let at = match (self.focus, next) {
                (Some(at), true) => (at + 1) % count,
                (Some(at), false) => (at + count - 1) % count,
                (None, true) => 0,
                (None, false) => count - 1,
            };
            quiet_button(
                if next { "Next" } else { "Back" },
                cx,
                move |this: &mut Editor, _, _| this.focus_difference(Some(at)),
            )
        };
        if count == 0 {
            tools = tools.child(bold("No changes", 14.).px(px(10.)));
        } else {
            let label = match (count, self.focus) {
                (1, None) => "Show change".into(),
                (1, Some(_)) => "Show all".into(),
                (_, Some(at)) => format!("{} / {count}", at + 1),
                (_, None) => format!("{count} changes"),
            };
            let focus = self.focus.is_none().then_some(0);
            tools = tools
                .child(toggle(self.extras.update.is_none()))
                .child(toggle(self.extras.update.is_some()))
                .when(count > 1, |s| s.child(step(false)))
                .child(
                    quiet_button(label, cx, move |this: &mut Editor, _, _| {
                        this.focus_difference(focus)
                    })
                    .w(px(112.)),
                )
                .when(count > 1, |s| s.child(step(true)));
        }
        let close = cross(INK, cx, |this: &mut Editor, _, _| this.close_inspection());
        let detail = self
            .focus
            .map(|at| &self.changes[at])
            .or_else(|| self.changes.iter().find(|d| d.card.is_none()));
        let mut caption = row()
            .gap(px(9.))
            .px(px(9.))
            .max_w(view.width - px(56.))
            .child(one_line(bold(self.title.clone(), 13.)).max_w(px(210.)));
        if let Some(d) = detail {
            let mut parts = vec![];
            if let Some(id) = &d.card {
                parts.push(self.side(id).paths.get(id).unwrap_or(id).clone());
            }
            parts.push(d.text.clone());
            if self.focus.is_some()
                && let Err(why) = &self.action
                && !why.is_empty()
                && !d.text.contains(why)
            {
                parts.push(why.clone());
            }
            let text = parts.join("   ›   ");
            caption = caption.child(dot(color(&d.change))).child(tipped(
                one_line(said(text.clone())),
                "comparison-detail".into(),
                &text,
            ));
            if let Ok(action) = &self.action {
                let companions = action.companions();
                let take = if self.extras.update.is_some() {
                    "Use saved"
                } else {
                    "Take back"
                };
                let label = if companions == 0 {
                    take.into()
                } else {
                    format!("{take} + {companions} more")
                };
                caption = caption.child(button(label, YELLOW, cx, |this: &mut Editor, _, cx| {
                    this.restore_difference(cx)
                }));
            }
        }
        if let Some(update) = &self.extras.update {
            if self.focus.is_none() && update.edited {
                caption = caption.child(said("This copy has edits"));
            }
            if !update.edited {
                tools = tools.child(button("Update", YELLOW, cx, |this: &mut Editor, _, cx| {
                    this.update_groups(false, cx)
                }));
            }
            if let Some(batch) = &update.others {
                let count = batch.ids.len();
                let title = if update.edited {
                    format!("Update {count} unedited")
                } else {
                    format!("Update all {count}")
                };
                tools = tools.child(quiet_button(title, cx, |this: &mut Editor, _, cx| {
                    this.update_groups(true, cx)
                }));
            }
        }
        let tools = tools.child(close);
        let mut bar = slip()
            .items_center()
            .p(px(9.))
            .gap(px(6.))
            .child(caption)
            .child(tools);
        if let Some(text) = &self.warning {
            bar = bar.child(tipped(
                one_line(bold(text.clone(), 13.))
                    .max_w(view.width - px(100.))
                    .text_color(rgb(palette::blend(palette::RED, INK, 0.43))),
                "update-cables".into(),
                text,
            ));
        }
        row()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(18.))
            .justify_center()
            .child(bar)
    }

    fn show_marks(&self, camera: Camera, world: Bounds<Pixels>, cx: &Context<Editor>) -> Vec<Div> {
        let mut badges = vec![];
        let here = self.home.as_deref();
        let index = usize::from(!self.earlier);
        let main = &self.sides[index];
        let other = &self.sides[1 - index];
        for (id, indices) in &self.marks {
            let side = if main.bounds.contains_key(id) && main.home(id) == here {
                main
            } else {
                other
            };
            if side.home(id) != here {
                continue;
            }
            let Some(&room) = side.bounds.get(id) else {
                continue;
            };
            if !room.intersects(&world) {
                continue;
            }
            let at = self
                .focus
                .filter(|at| indices.contains(at))
                .unwrap_or(indices[0]);
            let d = &self.changes[at];
            let selected = self.focus == Some(at);
            let (mut shown, inside): (Vec<_>, Vec<_>) = indices
                .iter()
                .copied()
                .partition(|&i| self.changes[i].card.as_ref() == Some(id));
            if shown.len() > 2 || (shown.len() == 2 && !inside.is_empty()) {
                shown = vec![if shown.contains(&at) { at } else { shown[0] }];
            }
            shown.extend(inside.first());
            if camera.scale() < 0.38 && !selected {
                shown.clear();
            }
            let paper = side.cast.snapshot().insides.contains_key(id);
            let mut b = Bounds::new(camera.project(room.origin), camera.project_size(room.size))
                .dilate(px(5.));
            if paper {
                let top = if shown.is_empty() { px(0.) } else { px(13.) };
                b.origin.y -= top;
                b.size.height += top + px(4. * camera.scale());
                if shown.len() > 1 {
                    b.size.height += px(13.);
                }
            }
            let c = color(&d.change);
            let opacity = if self.focus.is_some() && !selected {
                0.54
            } else if d.change == Change::Moved {
                0.72
            } else {
                1.
            };
            let outline = div()
                .absolute()
                .inset_0()
                .border_color(rgb(c))
                .border(px(if selected { 3. } else { 2. }))
                .rounded(px(14.))
                .opacity(opacity);
            let mut mark = cards::place(div(), b).child(outline);
            for (row_index, i) in shown.into_iter().enumerate() {
                let y = if paper && row_index > 0 {
                    b.size.height - px(13.)
                } else {
                    px(row_index as f32 * 28. - 13.)
                };
                let change = &self.changes[i];
                let label = if change.card.as_ref() != Some(id) {
                    format!("{} inside", inside.len())
                } else if let Change::Cable(port, _) = &change.change {
                    format!("Cable · {}", side.label(id, Part::Input, port))
                } else {
                    change.text.clone()
                };
                let color = color(&change.change);
                let tag = row()
                    .absolute()
                    .top(y)
                    .right(px(-1.))
                    .h(px(27.))
                    .max_w(px(275.))
                    .px(px(11.))
                    .rounded_full()
                    .bg(rgb(color))
                    .border_2()
                    .border_color(rgb(INK))
                    .text_color(rgb(INK))
                    .cursor_pointer()
                    .child(one_line(bold(label, 13.)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this: &mut Editor, _, _, cx| {
                            cx.stop_propagation();
                            this.focus_difference(Some(i));
                            cx.notify();
                        }),
                    );
                mark = mark.child(tag);
            }
            badges.push(mark);
        }
        badges
    }

    pub(super) fn show(
        &mut self,
        editor: &mut Editor,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Div {
        let view = window.viewport_size();
        if self.changes.is_empty() && self.root.is_none() {
            return div()
                .absolute()
                .inset_0()
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(self.toolbar(view, cx));
        }
        for (id, control) in &mut self.controls {
            if control.hands.is_none()
                && let Some(display) = editor.worker.previews.displays.get(id)
                && display.limits.is_some()
            {
                let mut hands = HashSet::new();
                display.visit(&mut |part| {
                    for grasp in Grasp::of(part) {
                        if control.settings.iter().any(|key| grasp.turns(key))
                            && let Grasp::Button { place, .. } | Grasp::Knob { place, .. } = grasp
                        {
                            hands.insert(place);
                        }
                    }
                });
                control.hands = Some(hands);
            }
        }
        for side in &mut self.sides {
            side.measure(editor, window, cx);
        }
        if self.camera.is_none() {
            self.camera = Some(self.frame(view));
        }
        let camera = self.camera.unwrap();
        let now = Instant::now();
        let t = self.slide.at(now);
        if self.slide.moving(now) {
            window.request_animation_frame();
        }
        let home = self.home.as_deref();
        let mut layers = vec![];
        let world = camera.unproject_bounds(Bounds::new(Pos::default(), view));
        let mut cables = vec![];
        let scale = camera.scale();
        let mut ghosts = vec![];
        for (index, weight) in [t, 1. - t].into_iter().enumerate() {
            let [ref mut old, ref mut new] = self.sides;
            let (side, other) = if index == 0 { (old, new) } else { (new, old) };
            side.prepare(other, home, world, window);
            let slice = side.slice.as_ref().unwrap();
            let ghost = 0.32 + weight * 0.68;
            for (layer, sheet) in slice.links.iter().enumerate() {
                let opacity = if layer == 1 { ghost } else { weight };
                let Some(sheet) = sheet.as_ref().filter(|_| opacity > 0.).cloned() else {
                    continue;
                };
                let line = canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        sheet.paint(
                            bounds.origin + camera.pan,
                            Pose {
                                scale,
                                ..Pose::STILL
                            },
                            window,
                            cx,
                        );
                    },
                )
                .absolute()
                .inset_0();
                cables.push(div().absolute().inset_0().opacity(opacity).child(line));
            }
            let visible = slice.cards.iter().filter_map(|(id, bounds, unique)| {
                let (bounds, unique) = (*bounds, *unique);
                if !unique && weight <= 0. {
                    return None;
                }
                let screen = Bounds::new(
                    camera.project(bounds.origin),
                    camera.project_size(bounds.size),
                );
                let opacity = if unique {
                    ghost
                } else if index == 0 && other.bounds.get(id) == Some(&bounds) {
                    1.
                } else {
                    weight
                };
                Some((id, screen, opacity, unique && weight < 0.5))
            });
            std::mem::swap(&mut editor.controls.closed, &mut side.closed);
            editor.at_scale(scale, |editor| {
                side.cast.play(editor, |editor| {
                    for (id, screen, opacity, faint) in visible {
                        let empty = Marked::default();
                        let data = CardData {
                            marked: self.controls.get(id).or(Some(&empty)),
                            ..editor.card_data(id)
                        };
                        let card = match editor.place_of(id).unwrap() {
                            Place::Node(node) if data.display.is_none() => {
                                let name = node.name.as_deref().unwrap_or_else(|| {
                                    editor.worker.title(&editor.worker.snapshot, node)
                                });
                                let label = one_line(bold(name, 15. * scale)).text_color(rgb(INK));
                                let card = editor
                                    .shell(data.layout, cx)
                                    .items_center()
                                    .justify_center()
                                    .child(label);
                                editor.with_jacks(card, data)
                            }
                            Place::Node(node) => {
                                editor.render_card(data, &node.kind, Guise::Stocked, cx)
                            }
                            Place::Group(group) => {
                                let lines = editor.door_lines(data, cx);
                                let card = editor.group_card(data, group, cx).child(lines);
                                editor.with_jacks(card, data)
                            }
                            _ => editor.with_jacks(editor.end_card(data, cx), data),
                        };
                        let card = cards::place(card, screen).opacity(opacity);
                        if faint {
                            ghosts.push(card);
                        } else {
                            layers.push(card);
                        }
                    }
                })
            });
            std::mem::swap(&mut editor.controls.closed, &mut side.closed);
        }
        let gestures = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_any_mouse_down(cx.listener(|this: &mut Editor, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                if let Some(state) = this.comparison() {
                    state.drag = Some(e.position);
                }
            }))
            .on_mouse_move(cx.listener(|this: &mut Editor, e: &MouseMoveEvent, _, cx| {
                if let Some(state) = this.comparison()
                    && let Some(last) = state.drag
                    && let Some(camera) = &mut state.camera
                {
                    if e.pressed_button.is_some() {
                        camera.pan += e.position - last;
                        state.drag = Some(e.position);
                        cx.notify();
                    } else {
                        state.drag = None;
                    }
                }
            }))
            .on_scroll(cx.listener(|this: &mut Editor, e: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                if let Some(camera) = this.comparison().and_then(|s| s.camera.as_mut()) {
                    camera.scroll(
                        e.position,
                        e.delta,
                        [e.modifiers.shift, e.modifiers.control],
                        LEAST_ZOOM,
                    );
                    cx.notify();
                }
            }));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .overflow_hidden()
            .child(paper::sheet(camera.pan, scale, home.is_some()))
            .children(ghosts)
            .children(layers)
            .children(cables)
            .child(gestures)
            .children(self.show_marks(camera, world, cx))
            .child(self.toolbar(view, cx))
    }
}
