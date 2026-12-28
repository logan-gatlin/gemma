use super::{
    inspection::Study,
    palette::{CREAM, CREASE, INK, MIST, ORANGE, SKY, YELLOW},
    *,
};
use gemma::{InputRead, InputSource, Retention, TraceCapture, TracedOutput, TracedRun};
use indexmap::IndexSet;

struct Stop {
    socket: Socket,
    port: String,
    value: String,
    warning: bool,
    possible: bool,
    partial: bool,
    next: Vec<usize>,
}

impl Stop {
    fn id(&self) -> &str {
        &self.socket.endpoint.node
    }

    fn color(&self, focus: bool) -> u32 {
        if self.warning {
            ORANGE
        } else if self.possible {
            MIST
        } else if focus {
            YELLOW
        } else {
            CREAM
        }
    }

    fn label(&self) -> String {
        if self.partial {
            format!("Some items   ·   {}", self.value)
        } else if self.possible {
            format!("Possible   ·   {}", self.value)
        } else {
            self.value.clone()
        }
    }
}

pub(super) struct Trace {
    time: f64,
    stops: Vec<Stop>,
    paths: HashMap<String, String>,
    pub(super) cards: Rc<HashMap<String, usize>>,
    pub(super) wires: HashMap<Endpoint, bool>,
    links: Vec<(usize, usize)>,
    at: usize,
    choice: usize,
    back: Vec<(usize, usize)>,
}

fn age(ms: f64) -> String {
    if ms < 1000. {
        format!("{ms:.0} ms")
    } else if ms < 60000. {
        format!("{:.1} s", ms / 1000.)
    } else {
        format!("{:.0} min", ms / 60000.)
    }
}

#[derive(Clone, Copy, Default)]
struct Signal<'a> {
    value: Option<&'a str>,
    age: Option<f64>,
    held: bool,
    remote: bool,
}

impl<'a> From<&'a TracedOutput> for Signal<'a> {
    fn from(output: &'a TracedOutput) -> Self {
        Self {
            value: output.value.as_deref(),
            age: output.age,
            held: output.held,
            remote: output.remote,
        }
    }
}

fn across(editor: &Editor, port: &Endpoint) -> Option<Endpoint> {
    let node = match editor.place_of(&port.node)? {
        Place::Group(group) => group.outlet(),
        Place::Inlet(group) => group.id.clone(),
        _ => return None,
    };
    Some(Endpoint {
        node,
        port: port.port.clone(),
    })
}

fn boundaries<'a>(
    editor: &Editor,
    runs: &'a HashMap<String, TracedRun>,
    feeds: &HashMap<&Endpoint, &Endpoint>,
) -> HashMap<Socket, Signal<'a>> {
    let routes = &editor.worker.snapshot.routes;
    let mut ports = HashMap::new();
    for (&to, &from) in feeds {
        let Some(read) = runs.get(&to.node).and_then(|run| run.inputs.get(&to.port)) else {
            continue;
        };
        if read.source != InputSource::Cable || routes.waits(to) {
            continue;
        }
        let mut first = from;
        let mut visited = HashSet::new();
        while visited.insert(first) {
            let Some(other) = across(editor, first) else {
                break;
            };
            let owner = match editor.place_of(&first.node) {
                Some(Place::Group(group)) if group.independent => group.id.as_str(),
                _ => routes.owner(&first.node),
            };
            let signal = if let Some(delivered) = read.via.get(owner) {
                Signal::from(delivered)
            } else if routes.late(first, to) {
                Signal {
                    value: read.raw.as_deref().or(read.value.as_deref()),
                    ..Signal::default()
                }
            } else {
                break;
            };
            ports.insert(
                Socket {
                    endpoint: first.clone(),
                    input: false,
                },
                signal,
            );
            let held = signal.held
                && matches!(editor.place_of(&first.node), Some(Place::Inlet(group)) if group.independent);
            ports.insert(
                Socket {
                    endpoint: other.clone(),
                    input: true,
                },
                Signal { held, ..signal },
            );
            if routes.waits(&other) {
                break;
            }
            let Some(&prior) = feeds.get(&other) else {
                break;
            };
            first = prior;
        }
    }
    ports
}

fn label_space(
    text: &str,
    card: Bounds<Pixels>,
    port: Pos,
    input: bool,
    screen: Bounds<Pixels>,
    taken: &mut Vec<Bounds<Pixels>>,
    window: &Window,
) -> Option<Bounds<Pixels>> {
    let run = gpui::TextRun {
        len: text.len(),
        font: gpui::font(fonts::TITLE).bold(),
        color: rgb(INK).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.to_owned().into(), px(13.), &[run], None);
    let size = size((line.width + px(26.)).min(px(310.)), px(28.));
    let edge = if input {
        card.left()
    } else {
        card.right() - size.width
    };
    let side = if input {
        card.left() - size.width - px(5.)
    } else {
        card.right() + px(5.)
    };
    let above = card.top() - size.height - px(5.);
    let below = card.bottom() + px(5.);
    let places = [
        point(side, port.y - size.height - px(10.)),
        point(side, port.y + px(10.)),
        point(edge, above),
        point(edge, below),
        point(card.center().x - size.width * 0.5, above),
        point(card.center().x - size.width * 0.5, below),
    ];
    for origin in places {
        let area = Bounds::new(origin, size);
        if screen.contains(&origin)
            && screen.contains(&area.bottom_right())
            && taken.iter().all(|other| !other.intersects(&area))
        {
            taken.push(area.dilate(px(3.)));
            return Some(area);
        }
    }
    None
}

impl Trace {
    fn choices(&self) -> impl Iterator<Item = usize> {
        self.stops[self.at]
            .next
            .iter()
            .copied()
            .filter(|to| *to != self.at && !self.back.iter().any(|(at, _)| at == to))
    }

    fn next(&self) -> Option<usize> {
        self.choices().nth(self.choice)
    }

    fn title<'a>(&'a self, stop: &'a Stop) -> &'a str {
        self.paths
            .get(stop.id())
            .map_or_else(|| stop.id(), String::as_str)
    }

    fn build(editor: &Editor, start: Socket, TraceCapture { time, runs }: TraceCapture) -> Self {
        let snapshot = &editor.worker.snapshot;
        let routes = &snapshot.routes;
        let feeds: HashMap<_, _> = snapshot
            .graph
            .connections
            .iter()
            .map(|wire| (&wire.to, &wire.from))
            .collect();
        let borders = boundaries(editor, &runs, &feeds);
        let mut pending = IndexSet::from([start]);
        let mut stops = Vec::new();
        let mut links = Vec::new();
        let mut cards = HashMap::new();
        let mut wires = HashMap::new();
        while let Some(socket) = pending.get_index(stops.len()).cloned() {
            let at = stops.len();
            let Socket {
                endpoint: end,
                input,
            } = &socket;
            let (id, key) = (&end.node, &end.port);
            let run = runs.get(id);
            let from = feeds.get(end).copied().filter(|_| *input);
            let place = editor.place_of(id);
            let spec = snapshot.interfaces.get(id);
            let name =
                |input, port: &str| spec.map_or_else(|| port.to_owned(), |s| s.name(input, port));
            let port = name(*input, key);
            let taken = run.and_then(|run| run.inputs.get(key)).filter(|_| *input);
            let partial = taken.is_some_and(|input| input.read == InputRead::Partial);
            let start = if *input { from } else { Some(end) };
            let start = start.and_then(|from| routes.source(from));
            let origin = start.and_then(|start| runs.get(&start.node));
            let output = start.and_then(|start| origin?.outputs.get(&start.port));
            let signal = borders
                .get(&socket)
                .copied()
                .or_else(|| output.map(Signal::from))
                .unwrap_or_default();
            let last = taken
                .and_then(|input| input.value.as_deref())
                .or(signal.value);
            let mut warning = last == Some("Nothing");
            let mut value = last.unwrap_or("Unknown").to_owned();
            let mut possible = false;
            let mut next = vec![];
            let mut follow = |endpoint, input| {
                let (i, _) = pending.insert_full(Socket { endpoint, input });
                next.push(i);
                i
            };
            if *input {
                let unused = taken.is_some_and(|input| input.read == InputRead::Unused);
                possible = partial
                    || matches!(place, Some(Place::Node(_)))
                        && taken.is_none_or(|input| input.read == InputRead::Possible);
                if let Some(run) = run.filter(|run| run.remote) {
                    if matches!(place, Some(Place::Node(node)) if node.kind == gemma::TRANSMITTER)
                        && let Some(sent) = &run.transmission
                    {
                        value = format!("Remote   ·   {sent}");
                        possible = false;
                    } else {
                        value = "Remote input".to_owned();
                    }
                } else if let Some(from) = from {
                    if snapshot.misfit(end).is_some()
                        || taken.is_some_and(|input| input.source != InputSource::Cable)
                    {
                        let rejected = signal.value.unwrap_or("Unknown");
                        value = format!("Rejected   ·   {rejected}");
                        warning = true;
                    } else if routes.waits(end) {
                        wires.insert(end.clone(), true);
                        value = format!("1 tick earlier   ·   {value}");
                        warning = true;
                    } else if taken.map_or(signal.held, |input| input.held) {
                        value = format!("Held   ·   {value}");
                        warning = true;
                    } else {
                        wires.insert(end.clone(), true);
                        follow(from.clone(), false);
                    }
                } else if matches!(place, Some(Place::Node(_))) {
                    let source = if taken.is_some_and(|input| input.source == InputSource::Hand) {
                        "By hand"
                    } else {
                        "Default"
                    };
                    value = format!("{source}   ·   {value}");
                } else {
                    value = "Not connected".into();
                    warning = true;
                }
                if unused {
                    value = format!("Not used   ·   {value}");
                }
                if matches!(place, Some(Place::Node(node)) if node.kind == gemma::TRANSMITTER)
                    && let Some(ms) = run.and_then(|run| run.age)
                {
                    value = format!("{value}   ·   {} older", age(ms));
                }
            } else {
                match place {
                    Some(Place::Inlet(_) | Place::Group(_)) => {
                        if !signal.remote
                            && let Some(other) = across(editor, end)
                        {
                            follow(other, true);
                        }
                        if start.is_none() {
                            value = "Not connected".into();
                            warning = true;
                        } else if matches!(place, Some(Place::Group(group)) if group.independent) {
                            if signal.remote || origin.is_some_and(|run| run.remote) {
                                value = format!("Remote   ·   {value}");
                            }
                            if let Some(ms) = signal.age {
                                value = format!("{value}   ·   {} older", age(ms));
                            } else if last.is_none() {
                                value = "No completed result".into();
                                warning = true;
                            }
                        }
                    }
                    Some(Place::Node(_)) if run.is_some_and(|run| run.remote) => {
                        value = format!("Remote   ·   {value}");
                    }
                    Some(Place::Node(_))
                        if run.is_some_and(|run| run.retention == Some(Retention::Held)) =>
                    {
                        value = format!("Held   ·   {value}");
                        warning = true;
                    }
                    Some(Place::Node(node)) if node.kind == gemma::RECEIVER => {
                        let channel = spec
                            .and_then(|spec| spec.tuned().find(|(_, send, _)| !*send))
                            .map(|(_, _, name)| name);
                        if let Some(channel) = channel {
                            let sender = run
                                .and_then(|run| run.senders.first())
                                .and_then(|id| snapshot.node(id));
                            if run.is_some_and(|run| run.earlier) {
                                value =
                                    format!("{channel}   ·   {value}   ·   Earlier transmission");
                                warning = true;
                            } else if let Some(sender) =
                                sender.filter(|node| node.kind == gemma::TRANSMITTER)
                            {
                                let sent = follow(gemma::on_air(&sender.id), true);
                                links.push((sent, at));
                                value = format!("{channel}   ·   {value}");
                            } else if let Some(sender) = sender {
                                value = format!("{channel}   ·   sent by {}", sender.id);
                            } else if last.is_none() {
                                value = format!("{channel}   ·   Unknown");
                                possible = true;
                            } else {
                                let silent = snapshot
                                    .graph
                                    .sender(&snapshot.interfaces, &channel)
                                    .is_some();
                                let reason = if silent { "Silent" } else { "No transmitter" };
                                value = format!("{channel}   ·   {reason}");
                                warning = true;
                            }
                        } else {
                            value = "No channel".to_owned();
                            warning = true;
                        }
                    }
                    Some(Place::Node(_)) => {
                        if run.is_some_and(|run| run.retention == Some(Retention::Mixed)) {
                            value = format!("Uses previous   ·   {value}");
                        }
                        if let Some(spec) = spec {
                            let route = run.and_then(|run| run.route.as_deref());
                            let mut inputs = vec![];
                            for input in spec.inputs.keys() {
                                let read = run.and_then(|run| run.inputs.get(input));
                                if read.is_some_and(|input| input.read == InputRead::Unused)
                                    || spec.covers(true, input)
                                {
                                    continue;
                                }
                                let end = Endpoint {
                                    node: id.clone(),
                                    port: input.clone(),
                                };
                                let wired = feeds.contains_key(&end);
                                if !wired && read.is_none_or(|input| input.value.is_none()) {
                                    continue;
                                }
                                inputs.push((route != Some(input.as_str()), !wired, end));
                            }
                            inputs.sort_by_key(|(other, local, _)| (*other, *local));
                            for (_, _, end) in inputs {
                                follow(end, true);
                            }
                            if let Some(input) =
                                route.filter(|input| spec.owner(true, input).is_some())
                            {
                                value =
                                    format!("{}   ·   {value}", words::capital(&name(true, input)));
                            }
                        }
                    }
                    _ => {}
                }
                if let Some(error) = run.and_then(|run| run.error.as_ref()) {
                    value = error.clone();
                    warning = true;
                }
            }
            cards.entry(id.clone()).or_insert(at);
            stops.push(Stop {
                socket,
                port,
                value,
                warning,
                possible,
                partial,
                next,
            });
        }
        for (i, stop) in stops.iter().enumerate() {
            let mut home = routes.home(stop.id());
            while let Some(group) = home {
                cards.entry(group.to_owned()).or_insert(i);
                home = routes.home(group);
            }
        }
        let mut certain = HashSet::new();
        let mut queue = vec![0];
        while let Some(i) = queue.pop() {
            if !stops[i].possible && certain.insert(i) {
                queue.extend(&stops[i].next);
            }
        }
        for (i, stop) in stops.iter_mut().enumerate() {
            stop.possible = !certain.contains(&i);
            if stop.socket.input
                && let Some(sure) = wires.get_mut(&stop.socket.endpoint)
            {
                *sure = !stop.possible;
            }
        }
        Self {
            time,
            stops,
            paths: editor.inspection_paths(),
            cards: Rc::new(cards),
            wires,
            links,
            at: 0,
            choice: 0,
            back: vec![],
        }
    }
}

impl Editor {
    pub(super) fn value_trace(&self) -> Option<&Trace> {
        let Study::Trace(trace) = &self.inspection.as_ref()?.study else {
            return None;
        };
        Some(trace)
    }

    fn trace_mut(&mut self) -> Option<&mut Trace> {
        let Study::Trace(trace) = &mut self.inspection.as_mut()?.study else {
            return None;
        };
        Some(trace)
    }

    pub(super) fn trace_value(
        &mut self,
        socket: Socket,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let revision = self.worker.snapshot.edits();
        let answer = self.worker.ask(|live| live.trace_values());
        let task = cx.spawn_in(window, async move |this, cx| {
            let runs = cx.background_spawn(async move { answer.recv() }).await;
            let _ = this.update_in(cx, |editor, window, cx| {
                if editor.worker.snapshot.edits() != revision {
                    editor.close_inspection();
                    cx.notify();
                    return;
                }
                let Ok(Ok(runs)) = runs else {
                    editor.close_inspection();
                    editor.say(None, "Could not read the last values.".to_owned(), cx);
                    return;
                };
                let trace = Trace::build(editor, socket, runs);
                let Some(inspection) = &mut editor.inspection else {
                    return;
                };
                inspection.study = Study::Trace(trace);
                editor.frame_trace(window);
                cx.notify();
            });
        });
        self.inspect(Study::Tracing { _task: task }, cx);
    }

    fn frame_trace(&mut self, window: &Window) {
        let Some(trace) = self.value_trace() else {
            return;
        };
        let current = &trace.stops[trace.at];
        let id = current.id().to_owned();
        self.visit_card(&id, window.viewport_size(), 48., |editor, focus, area| {
            let trace = editor.value_trace().unwrap();
            let ids = trace.cards.keys().filter(|id| editor.here(id));
            let all = editor.extent(ids.map(String::as_str)).unwrap_or(focus);
            let whole = Camera::framing(all, area, 1.1);
            if whole.scale() >= 0.55 {
                return whole;
            }
            let current = &trace.stops[trace.at];
            let next = current.next.iter().map(|&i| trace.stops[i].id());
            let near = editor.extent(next.filter(|id| editor.here(id)));
            let pair = near.map_or(focus, |near| near.union(&focus));
            let camera = Camera::framing(pair, area, 1.);
            if camera.scale() >= 0.6 {
                camera
            } else {
                Camera::framing(focus, area, 1.)
            }
        });
    }

    fn follow_trace(&mut self, target: Option<usize>, window: &Window) {
        let Some(trace) = self.trace_mut() else {
            return;
        };
        if let Some(target) = target {
            if target == trace.at || trace.back.iter().any(|&(at, _)| at == target) {
                return;
            }
            trace.back.push((trace.at, trace.choice));
            (trace.at, trace.choice) = (target, 0);
        } else if let Some(before) = trace.back.pop() {
            (trace.at, trace.choice) = before;
        }
        self.frame_trace(window);
    }

    pub(super) fn trace_beams(&self, trace: &Trace) -> Vec<radio::Beam> {
        trace
            .links
            .iter()
            .filter_map(|&(sent, heard)| {
                let from = self.seat_of(trace.stops[sent].id())?;
                let to = self.seat_of(trace.stops[heard].id())?;
                if from == to {
                    return None;
                }
                Some(radio::Beam::between(
                    point(from.right(), from.center().y),
                    point(to.left(), to.center().y),
                    if trace.stops[sent].possible {
                        MIST
                    } else {
                        YELLOW
                    },
                ))
            })
            .collect()
    }

    fn trace_marks(
        &self,
        trace: &Trace,
        view: gpui::Size<Pixels>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let mut marks = vec![];
        let screen = Bounds::new(Pos::default(), view);
        let current = &trace.stops[trace.at];
        let next = trace.next();
        let click = |index| {
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.follow_trace(Some(index), window);
                cx.notify();
            })
        };
        let mut taken: Vec<_> = self
            .order
            .iter()
            .filter_map(|id| self.card_extent(id))
            .map(|card| self.seat(card).dilate(px(6.)))
            .filter(|area| area.intersects(&screen))
            .collect();
        let room = Bounds::from_corners(
            pos(4., BAR + 4.),
            point(view.width - px(4.), view.height - px(67.)),
        );
        let mut labels = vec![];
        for (id, &index) in trace.cards.iter() {
            if !self.here(id) {
                continue;
            }
            let Some(extent) = self.card_extent(id) else {
                continue;
            };
            let bounds = self.seat(extent).dilate(px(5.));
            if !screen.intersects(&bounds) {
                continue;
            }
            let focus = current.id() == id;
            let index = if focus { trace.at } else { index };
            let stop = &trace.stops[index];
            let color = stop.color(focus);
            let target = if focus {
                next.unwrap_or(index)
            } else if matches!(self.place_of(id), Some(Place::Group(_))) && id == stop.id() {
                stop.next.first().copied().unwrap_or(index)
            } else {
                index
            };
            marks.push(
                div()
                    .absolute()
                    .left(bounds.left())
                    .top(bounds.top())
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .rounded(px(12.))
                    .border_2()
                    .border_color(rgb(color))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, click(target)),
            );
            labels.push((index, bounds, focus));
        }
        for (i, stop) in trace.stops.iter().enumerate() {
            if !self.here(stop.id()) {
                continue;
            }
            let shown = if current.id() == stop.id() {
                trace.at
            } else {
                trace.cards[stop.id()]
            };
            let input = stop.socket.input;
            if i != shown
                && stop.warning
                && stop.value != trace.stops[shown].value
                && let Some(card) = self.card_extent(stop.id())
            {
                labels.push((i, self.seat(card).dilate(px(5.)), false));
            }
            if input
                && !stop.warning
                && !trace.wires.contains_key(&stop.socket.endpoint)
                && Some(i) != next
                && i != trace.at
            {
                continue;
            }
            let Some(at) = self.socket_point(&stop.socket.endpoint, input) else {
                continue;
            };
            let at = self.camera.project(at);
            if !screen.contains(&at) {
                continue;
            }
            let chosen = i == trace.at || Some(i) == next;
            let color = stop.color(chosen);
            let radius = (PORT_RADIUS * self.camera.scale() + 3.).max(7.);
            marks.push(
                div()
                    .absolute()
                    .left(at.x - px(radius))
                    .top(at.y - px(radius))
                    .size(px(radius * 2.))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(color))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, click(i)),
            );
        }
        labels.sort_by_key(|(index, card, focus)| (!focus, card.top(), card.left(), *index));
        for (i, card, focus) in labels {
            let stop = &trace.stops[i];
            let color = stop.color(focus);
            let text = stop.label();
            let input = stop.socket.input;
            let port = if self.here(stop.id()) {
                self.socket_point(&stop.socket.endpoint, input)
                    .map(|at| self.camera.project(at))
            } else {
                None
            }
            .unwrap_or(card.center());
            let room = label_space(&text, card, port, input, room, &mut taken, window);
            let area = room.unwrap_or_else(|| Bounds::centered_at(port, size(px(12.), px(12.))));
            let label = row()
                .absolute()
                .left(area.left())
                .top(area.top())
                .w(area.size.width)
                .h(area.size.height)
                .rounded_full()
                .bg(rgb(color))
                .border_2()
                .border_color(rgb(INK))
                .text_color(rgb(INK))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, click(i))
                .when(room.is_some(), |s| {
                    s.px(px(FORM_GAP)).child(one_line(bold(text.clone(), 13.)))
                })
                .child(tipped(
                    div().absolute().inset_0(),
                    format!("trace-{i}"),
                    &text,
                ));
            marks.push(label);
        }
        marks
    }

    pub(super) fn show_trace(
        &self,
        trace: &Trace,
        overlay: Div,
        view: gpui::Size<Pixels>,
        window: &Window,
        cx: &Context<Self>,
    ) -> (Div, Div) {
        let overlay = overlay.children(self.trace_marks(trace, view, window, cx));
        let stop = &trace.stops[trace.at];
        let title = format!("{}   ·   {}", trace.title(stop), stop.port);
        let mut bar = row()
            .gap(px(7.))
            .px(px(9.))
            .h(px(44.))
            .max_w(view.width - px(32.))
            .rounded(px(SHEET_RADIUS))
            .shadow(rim())
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .when(!trace.back.is_empty(), |s| {
                s.child(quiet_button("Back", cx, |this: &mut Self, window, _| {
                    this.follow_trace(None, window)
                }))
            })
            .child(symbol("search.svg", px(14.), INK))
            .child(bold(format!("At {:.3} s", trace.time / 1000.), 12.).flex_none())
            .child(one_line(bold(title, 14.)));
        if let Some(to) = trace.next() {
            let following = &trace.stops[to];
            let name = if stop.id() == following.id() {
                format!("{}   ·   {}", following.port, following.label())
            } else {
                trace.title(following).to_owned()
            };
            let count = trace.choices().count();
            let choose = |icon, at| {
                icon_button(icon, 12., INK, cx, move |this: &mut Self, _, _| {
                    if let Some(trace) = this.trace_mut() {
                        trace.choice = at;
                    }
                })
            };
            if count > 1 {
                bar = bar
                    .child(choose("up.svg", (trace.choice + count - 1) % count))
                    .child(bold(format!("{} / {count}", trace.choice + 1), 12.).flex_none())
                    .child(choose("down.svg", (trace.choice + 1) % count));
            }
            let go = row()
                .h(px(30.))
                .rounded(px(CONTROL_RADIUS))
                .px(px(PAD))
                .gap(px(7.))
                .min_w_0()
                .max_w(px(300.))
                .cursor_pointer()
                .bg(rgb(if following.possible { MIST } else { YELLOW }))
                .hover(|s| s.bg(rgb(SKY)))
                .child(symbol("back.svg", px(12.), INK))
                .child(one_line(bold(name, 13.)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.follow_trace(Some(to), window);
                        cx.notify();
                    }),
                );
            bar = bar.child(go);
        } else {
            bar = bar.child(
                one_line(bold(stop.label(), 13.))
                    .max_w(px(300.))
                    .px(px(SPACE))
                    .rounded(px(CONTROL_RADIUS))
                    .bg(rgb(CREASE)),
            );
        }
        let close = cross(INK, cx, |this: &mut Self, _, _| this.close_inspection());
        (overlay, bar.child(close))
    }
}
