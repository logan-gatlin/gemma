use super::*;
use crate::editor::{
    sources::Paths,
    variants::{self, Fit, Goal, Variant},
    worker::Reply,
    workspace::{Layout, Workspace},
};
use serde_json::json;
use std::time::Duration;

fn shelve(folder: &std::path::Path) -> Vec<Arc<Variant>> {
    for (name, color, weight) in [("Blue", [0, 0, 1], 3), ("Red", [1, 0, 0], 5)] {
        let graph = json!({
            "nodes":[
                {"id":"c", "kind":"color", "config":{"color":color}},
                {"id":"m", "kind":"mix", "config":{"weights":{"in0":weight}}}],
            "connections":[
                {"from":{"node":"c", "port":"color"}, "to":{"node":"m", "port":"in1"}}]});
        let workspace = json!({"version":1, "graph":graph});
        let saved = json!({"version":1, "node":"Mix", "main":"m", "workspace":workspace});
        let place = folder.join("Mix").join(name);
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join("variant.json"), saved.to_string()).unwrap();
    }
    variants::list(folder, &[])
}

struct Desk {
    folder: tempfile::TempDir,
    worker: Worker,
    events: UnboundedReceiver<Reply>,
    history: History,
    positions: HashMap<String, Pos>,
    placed: HashMap<String, Pos>,
    order: Vec<String>,
    expanded: HashSet<Target>,
    closed: Vec<Socket>,
    error: Option<String>,
    changes: Changes,
}

fn port(node: &str, port: &str) -> Endpoint {
    Endpoint {
        node: node.into(),
        port: port.into(),
    }
}

fn wire(from: [&str; 2], to: [&str; 2]) -> Edit {
    let from = WireSource::Output(port(from[0], from[1]));
    Edit::Connect(from, port(to[0], to[1]))
}

fn set<const N: usize>(ids: [&str; N]) -> HashSet<String> {
    ids.map(str::to_owned).into()
}

impl Desk {
    async fn new() -> Self {
        let (folder, paths) = Paths::fixture();
        Self::at(folder, paths).await
    }

    async fn at(folder: tempfile::TempDir, paths: Paths) -> Self {
        let (worker, events) = Worker::start_at(paths);
        let mut desk = Self {
            folder,
            worker,
            events,
            history: History::default(),
            positions: HashMap::new(),
            placed: HashMap::new(),
            order: vec![],
            expanded: HashSet::new(),
            closed: vec![],
            error: None,
            changes: Changes::default(),
        };
        desk.settle().await;
        desk
    }

    fn look<T>(&mut self, act: impl FnOnce(&mut History, &View) -> T) -> T {
        let view = View {
            worker: &self.worker,
            positions: &self.positions,
            placed: &self.placed,
            order: &self.order,
            expanded: &self.expanded,
            closed: &self.closed,
            moving: None,
        };
        act(&mut self.history, &view)
    }

    fn take(&mut self, reply: Reply) {
        let mut trip = None;
        let mut save = false;
        if let Reply::Edited {
            snapshot,
            library,
            error,
            ..
        } = &reply
        {
            save = error.is_none();
            if self.worker.travels() {
                trip = self.history.arrive(error.is_none());
            } else if error.is_none() {
                self.look(|history, view| history.record_edit(snapshot, view));
            }
            for (key, entry) in library.iter().flatten() {
                if let Some(old) = self.worker.library.get(key)
                    && old.stem != entry.stem
                {
                    self.history.rename(&old.stem, &entry.stem);
                }
            }
            let known = &snapshot.interfaces;
            self.positions.retain(|id, _| known.contains_key(id));
            self.order.retain(|id| known.contains_key(id));
        }
        self.error = self.worker.receive(reply).err();
        let known = &self.worker.snapshot.interfaces;
        if let Some(trip) = trip {
            let cards = Cards {
                positions: &mut self.positions,
                placed: &mut self.placed,
                order: &mut self.order,
                expanded: &mut self.expanded,
                closed: &mut self.closed,
            };
            trip.place(known, self.history.origin, cards);
            self.changes = trip.changes();
            assert!(known.keys().all(|id| self.positions.contains_key(id)));
        }
        for id in known.keys() {
            if !self.positions.contains_key(id) {
                let x = self.positions.len() as f32 * 440.;
                self.positions.insert(id.clone(), pos(x, 0.));
                self.order.push(id.clone());
            }
        }
        if save {
            self.save();
        }
    }

    fn save(&mut self) {
        let layout = Layout::new(
            &self.positions,
            &self.placed,
            &self.order,
            &self.expanded,
            &self.closed,
            Camera::default(),
            &mut Default::default(),
        );
        self.worker.save_workspace(layout);
    }

    fn ask(&mut self) {
        while let Some(way) = self.worker.departs() {
            let goal = self.look(|history, view| {
                let now = history.state(view);
                history.depart(way, now)
            });
            self.worker.send_to(goal);
        }
        self.worker.request_view(vec![], None, None, false);
    }

    async fn hear(&mut self) {
        let reply = tokio::time::timeout(Duration::from_secs(20), self.events.next());
        let reply = reply.await.expect("worker timed out").unwrap();
        self.take(reply);
    }

    async fn settle(&mut self) {
        loop {
            self.ask();
            if self.worker.settled() && !self.worker.behind() {
                break;
            }
            self.hear().await;
        }
    }

    async fn until(&mut self, done: impl Fn(&Self) -> bool) {
        while !done(self) {
            self.ask();
            self.hear().await;
        }
    }

    async fn press(&mut self, edits: impl IntoIterator<Item = Edit>) {
        self.worker.begin_step();
        for edit in edits {
            self.worker.queue(edit);
        }
        self.settle().await;
        assert_eq!(self.error, None);
    }

    async fn go(&mut self, way: Way) {
        self.worker.begin_step();
        self.worker.queue(Edit::Travel(way, None));
        self.settle().await;
    }

    async fn add(&mut self, kind: &str) -> String {
        self.press([Edit::Add(kind.into(), Pos::default())]).await;
        self.worker.snapshot.graph.nodes.last().unwrap().id.clone()
    }

    fn move_card(&mut self, id: &str, by: Pos) {
        let step = self.worker.begin_step();
        self.look(|history, view| {
            let before = history.state(view);
            history.record(step, "move", before);
        });
        *self.positions.get_mut(id).unwrap() += by;
        self.save();
    }

    fn picture(&self) -> (Value, HashMap<String, Pos>) {
        let saved = Workspace::capture(
            &self.worker.snapshot.graph,
            &self.worker.library,
            &self.worker.previews.displays,
            Layout::default(),
        );
        (json!(saved.graph), self.positions.clone())
    }

    fn setting(&self, id: &str, key: &str) -> Value {
        let nodes = &self.worker.snapshot.graph.nodes;
        let node = nodes.iter().find(|node| node.id == id).unwrap();
        node.config.get(key).cloned().unwrap_or_default()
    }

    fn steps(&self) -> [usize; 2] {
        [self.history.past.len(), self.history.future.len()]
    }

    fn write(&self, name: &str, source: &str) {
        let path = self.folder.path().join("library").join(name);
        std::fs::write(path, source).unwrap();
    }

    fn kind(&self, stem: &str) -> Option<String> {
        let mut kinds = self.worker.library.iter();
        let kind = kinds.find(|(_, entry)| entry.listed && entry.stem == stem);
        kind.map(|(key, _)| key.clone())
    }
}

#[tokio::test]
async fn closed_ports_come_back_with_their_card_and_closing_one_is_a_step() {
    let mut desk = Desk::new().await;
    let id = desk.add("math").await;
    let socket = |name: &str, input| Socket {
        endpoint: port(&id, name),
        input,
    };
    let (a, sum) = (socket("a", true), socket("value", false));
    let close = |desk: &mut Desk, socket: &Socket| {
        let step = desk.worker.begin_step();
        desk.look(|history, view| {
            let before = history.state(view);
            history.record(step, "close port", before);
        });
        desk.closed.push(socket.clone());
        desk.save();
    };
    close(&mut desk, &a);
    close(&mut desk, &sum);
    let saved = |desk: &Desk| -> usize {
        let file = std::fs::read(desk.folder.path().join("workspace.json")).unwrap();
        let file: Value = serde_json::from_slice(&file).unwrap();
        file["layout"]["closed"].as_array().map_or(0, Vec::len)
    };
    desk.settle().await;
    assert_eq!(saved(&desk), 2);

    desk.press([Edit::Delete(set([&id]))]).await;
    desk.closed.clear();
    desk.go(Way::Undo).await;
    assert!(desk.closed.contains(&a) && desk.closed.contains(&sum));
    assert_eq!(saved(&desk), 2);

    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set([&id]));
    assert!(desk.closed == [a.clone()]);
    desk.go(Way::Undo).await;
    assert!(desk.closed.is_empty());
    assert_eq!(saved(&desk), 0);
    desk.go(Way::Redo).await;
    desk.go(Way::Redo).await;
    assert!(desk.closed == [a, sum]);
    assert_eq!(desk.steps(), [3, 1]);
}

#[tokio::test]
async fn every_edit_can_be_undone_and_redone_and_the_file_follows() {
    let mut desk = Desk::new().await;
    let mut pictures = vec![desk.picture()];
    macro_rules! press {
        ($($edit:expr),+) => {
            desk.press([$($edit),+]).await;
            pictures.push(desk.picture());
        };
    }
    let one = desk.add("number").await;
    pictures.push(desk.picture());
    let two = desk.add("math").await;
    pictures.push(desk.picture());
    press!(Edit::Set {
        id: one.clone(),
        values: Values::from([("value".into(), json!(7))]),
        scrub: None,
    });
    press!(wire([&one, "value"], [&two, "a"]));
    press!(Edit::OpenInput(port("mix-3", "in")));
    press!(Edit::SimulationHz(250));
    desk.move_card(&two, pos(66., -22.));
    pictures.push(desk.picture());
    press!(Edit::Group(
        vec![one.clone(), two.clone()],
        Pos::default(),
        vec![]
    ));
    let group = desk.worker.snapshot.graph.groups[0].clone();
    press!(Edit::RenameGroup(group.id.clone(), "Sum".into()));
    press!(Edit::AddPort(group.inlet()));
    let new = desk.worker.snapshot.graph.groups[0].inputs.last().unwrap();
    let new = port(&group.inlet(), new);
    press!(Edit::RenamePort(new.clone(), "extra".into()));
    press!(Edit::RemovePort(port(&group.inlet(), "extra")));
    press!(Edit::AddTo(
        group.id.clone(),
        "number".into(),
        Pos::default()
    ));
    press!(Edit::Disconnect(Socket {
        endpoint: port(&two, "a"),
        input: true,
    }));
    press!(Edit::Swap(two.clone(), "number".into(), Pos::default()));
    press!(
        Edit::Ungroup(group.id.clone()),
        Edit::Delete(set([&one, "color-1"]))
    );
    let all = pictures.len();
    assert_eq!(desk.steps(), [all - 1, 0]);
    for i in 1..all {
        assert_ne!(pictures[i - 1], pictures[i], "step {i}");
    }

    let file = desk.folder.path().join("workspace.json");
    let saved = || -> Value {
        let text = std::fs::read_to_string(&file).unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["graph"].take()
    };
    for picture in pictures.iter().rev().skip(1) {
        desk.go(Way::Undo).await;
        assert_eq!(desk.error, None);
        assert_eq!(desk.picture(), *picture);
        assert_eq!(saved(), picture.0);
    }
    assert_eq!(desk.steps(), [0, all - 1]);
    desk.go(Way::Undo).await;
    assert_eq!(desk.picture(), pictures[0]);
    for picture in &pictures[1..] {
        desk.go(Way::Redo).await;
        assert_eq!(desk.error, None);
        assert_eq!(desk.picture(), *picture);
    }
    assert_eq!(saved(), pictures[all - 1].0);

    desk.go(Way::Undo).await;
    let before: HashSet<_> = desk.positions.keys().cloned().collect();
    let id = desk.add("number").await;
    assert!(!before.contains(&id) && id != one);
    assert_eq!(desk.steps(), [all - 1, 0]);
}

#[tokio::test]
async fn a_variant_or_factory_settings_are_one_step_inside_a_group_too() {
    let mut desk = Desk::new().await;
    let shelf = shelve(&desk.folder.path().join("shelf"));
    let cards = vec!["color-2".to_owned(), "mix-3".to_owned()];
    desk.press([Edit::Group(cards, Pos::default(), vec![])])
        .await;
    let group = desk.worker.snapshot.graph.groups[0].id.clone();
    let mut pictures = vec![desk.picture()];
    let fit = |variant: &Arc<Variant>, goal| {
        let variant = variant.clone();
        Edit::Fit(Box::new(Fit { variant, goal }))
    };
    let add = Goal::Add {
        canvas: Some(group.clone()),
        kind: "mix".into(),
        at: Default::default(),
    };
    let apply = || Goal::Apply("mix-3".into());
    let swap = Goal::Swap("color-2".into(), Pos::default());
    for edit in [
        fit(&shelf[0], apply()),
        fit(&shelf[1], apply()),
        Edit::Reset(vec!["mix-3".into()]),
        fit(&shelf[1], add),
        fit(&shelf[0], swap),
    ] {
        desk.press([edit]).await;
        assert_ne!(desk.picture().0, pictures.last().unwrap().0);
        pictures.push(desk.picture());
    }
    let members = |picture: &(Value, HashMap<String, Pos>)| {
        let members = &picture.0["groups"][0]["members"];
        members.as_array().unwrap().len()
    };
    let sizes: Vec<_> = pictures.iter().map(members).collect();
    assert_eq!(sizes, [2, 3, 3, 3, 5, 6]);
    assert_eq!(desk.steps(), [6, 0]);
    for picture in pictures.iter().rev().skip(1) {
        desk.go(Way::Undo).await;
        assert_eq!(desk.picture(), *picture);
    }
    for picture in &pictures[1..] {
        desk.go(Way::Redo).await;
        assert_eq!(desk.picture(), *picture);
    }
}

#[tokio::test]
async fn one_press_is_one_step_and_what_changes_nothing_is_none() {
    let mut desk = Desk::new().await;
    let number = desk.add("number").await;
    let button = desk.add("button").await;
    let value = |value: i64| Values::from([("value".into(), json!(value))]);

    desk.worker.begin_step();
    for n in 1..=30 {
        desk.worker.set(&number, value(n));
        if n % 10 == 0 {
            desk.settle().await;
        }
    }
    assert_eq!(desk.steps(), [3, 0]);
    desk.worker.begin_step();
    for n in [31, 32, 30] {
        desk.worker.set(&number, value(n));
        desk.settle().await;
    }
    desk.worker.begin_step();
    desk.worker.set_field(&button, "pressed", json!(true));
    desk.settle().await;
    assert_eq!(desk.setting(&button, "pressed"), json!(true));
    desk.worker.release_button(&button, "pressed");
    desk.settle().await;
    assert_eq!(desk.steps(), [4, 0]);

    desk.go(Way::Undo).await;
    assert_ne!(desk.setting(&number, "value"), json!(30));
    assert_eq!(desk.changes.cards, set([&number]));
    assert_eq!(desk.steps(), [2, 1]);
    desk.worker.begin_step();
    desk.worker.set(&number, value(5));
    desk.worker.begin_step();
    desk.worker.set(&number, value(6));
    desk.go(Way::Undo).await;
    assert_eq!(desk.setting(&number, "value"), json!(5));
    assert_eq!(desk.steps(), [3, 1]);
    desk.go(Way::Redo).await;
    desk.go(Way::Redo).await;
    assert_eq!(desk.setting(&number, "value"), json!(6));
}

#[tokio::test]
async fn a_step_fits_the_code_that_the_nodes_have_now() {
    let gauge = |config: &str, output: &str| {
        format!(
            "export default {{ config: {{ {config} }}, outputs: {{ {output}: number() }}, \
             execute: () => ({{ {output}: 1 }}) }}"
        )
    };
    let mut desk = Desk::new().await;
    desk.write("gauge.js", &gauge("old: 1, kept: 1", "x"));
    desk.until(|desk| desk.kind("gauge").is_some()).await;
    let kind = desk.kind("gauge").unwrap();
    let id = desk.add(&kind).await;
    let math = desk.add("math").await;
    desk.press([wire([&id, "x"], [&math, "a"])]).await;
    let values = Values::from([("old".into(), json!(2)), ("kept".into(), json!(3))]);
    desk.worker.begin_step();
    desk.worker.set(&id, values);
    desk.settle().await;
    desk.press([Edit::Delete(set([&id]))]).await;
    let steps = desk.steps();

    let next = |desk: &Desk, kind: &str| desk.kind("gauge").is_some_and(|next| next != kind);
    let check = |desk: &Desk, old: Value, wired: bool| {
        assert_eq!(desk.error, None);
        assert_eq!(desk.setting(&id, "old"), old);
        assert_eq!(desk.setting(&id, "kept"), json!(3));
        let mut wires = desk.worker.snapshot.graph.connections.iter();
        assert_eq!(wires.any(|wire| wire.from.node == id), wired);
    };
    desk.write("gauge.js", &gauge("next: 1, kept: 1", "y"));
    desk.until(|desk| next(desk, &kind)).await;
    assert_eq!(desk.steps(), steps);
    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set([&id]));
    check(&desk, Value::Null, false);
    desk.go(Way::Redo).await;
    desk.go(Way::Undo).await;
    check(&desk, Value::Null, false);
    let kind = desk.kind("gauge").unwrap();
    desk.write("gauge.js", &gauge("old: 1, kept: 1", "x"));
    desk.until(|desk| next(desk, &kind)).await;
    check(&desk, json!(2), true);
    assert_eq!(desk.steps(), [steps[0] - 1, 1]);

    desk.go(Way::Redo).await;
    std::fs::remove_file(desk.folder.path().join("library/gauge.js")).unwrap();
    desk.until(|desk| desk.kind("gauge").is_none()).await;
    desk.go(Way::Undo).await;
    check(&desk, json!(2), true);
    desk.write("gauge.js", &gauge("old: 1, kept: 1", "x"));
    desk.until(|desk| desk.kind("gauge").is_some()).await;
    check(&desk, json!(2), true);
}

#[tokio::test]
async fn a_step_follows_the_renames_of_a_library() {
    let (folder, paths) = Paths::fixture();
    let library = folder.path().join("libraries/test");
    std::fs::create_dir_all(&library).unwrap();
    let write = |name: &str, text: &str| std::fs::write(library.join(name), text).unwrap();
    std::fs::write(
        folder.path().join("package.json"),
        r#"{"workspaces":["libraries/*"],"dependencies":{"test":"workspace:*"}}"#,
    )
    .unwrap();
    write(
        "package.json",
        r#"{"name":"test","gemma":{"nodes":{"old":"old.js"}}}"#,
    );
    write(
        "old.js",
        "export default { inputs: { start: input(number(), 0) }, outputs: { value: number() }, \
         execute: ({ inputs }) => ({ value: inputs.start }) }",
    );
    write(
        "new.js",
        "export default { inputs: { time: input(number(), 0) }, outputs: { result: number() }, \
         execute: ({ inputs }) => ({ result: inputs.time }) }",
    );
    let mut desk = Desk::at(folder, paths).await;
    let a = desk.add("test#old").await;
    let b = desk.add("test#old").await;
    desk.press([wire([&a, "value"], [&b, "start"])]).await;
    desk.worker.begin_step();
    desk.worker
        .set(&a, Values::from([("start".into(), json!(7))]));
    desk.settle().await;
    desk.press([Edit::Delete(set([&a]))]).await;

    write(
        "package.json",
        r#"{"name":"test","gemma":{"nodes":{"new":"new.js"},"renames":{"old":
        {"to":"new","inputs":{"start":"time"},"outputs":{"value":"result"}}}}}"#,
    );
    desk.until(|desk| desk.kind("test#new").is_some()).await;
    desk.go(Way::Undo).await;
    assert_eq!(desk.error, None);
    assert_eq!(desk.setting(&a, "time"), json!(7));
    let wires = &desk.worker.snapshot.graph.connections;
    let wires = wires.iter().filter(|wire| wire.to.node == b);
    let wires: Vec<_> = wires.map(|wire| (&wire.from, &wire.to)).collect();
    assert_eq!(wires, [(&port(&a, "result"), &port(&b, "time"))]);
    desk.go(Way::Undo).await;
    assert_eq!(desk.setting(&a, "time"), Value::Null);
}

#[tokio::test]
async fn cards_go_back_to_their_places_wherever_the_origin_is() {
    let mut desk = Desk::new().await;
    let start = desk.positions.clone();
    desk.move_card("color-1", pos(44., 88.));
    desk.press([Edit::Delete(set(["color-2"]))]).await;
    let by = pos(-220., 22.);
    desk.history.shift(by);
    desk.positions.values_mut().for_each(|at| *at += by);
    assert_eq!(desk.look(|history, view| history.state(view)).origin, by);

    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set(["color-2"]));
    assert_eq!(desk.changes.ends, set(["mix-3"]));
    assert_eq!(desk.positions["color-2"], start["color-2"] + by);
    assert_eq!(desk.order.len(), 3);
    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set(["color-1"]));
    let back: HashMap<_, _> = start
        .iter()
        .map(|(id, at)| (id.clone(), *at + by))
        .collect();
    assert_eq!(desk.positions, back);
    desk.go(Way::Redo).await;
    desk.go(Way::Redo).await;
    assert_eq!(desk.changes.gone, set(["color-2"]));
    assert_eq!(
        desk.positions["color-1"],
        start["color-1"] + by + pos(44., 88.)
    );
}

#[tokio::test]
async fn the_history_stays_small_and_shares_what_is_the_same() {
    let mut desk = Desk::new().await;
    let text = desk.add("text").await;
    let mut now = desk.look(|history, view| history.state(view));
    let next = |now: &mut State, size: usize, n: usize| {
        let node = now.parts.nodes.last_mut().unwrap();
        let mut new = (**node).clone();
        assert_eq!(new.id, text);
        new.config
            .insert("text".into(), json!(format!("{n}{}", "-".repeat(size))));
        *node = Arc::new(new);
        std::mem::replace(now, now.clone())
    };
    let history = &mut desk.history;
    for n in 0..STEPS as u64 + 50 {
        let before = next(&mut now, 10, n as usize);
        history.record(n, "change text", before);
    }
    assert_eq!(history.past.len(), STEPS);
    let [.., first, last] = &history.past[..] else {
        panic!()
    };
    assert!(Arc::ptr_eq(
        &first.state.parts.nodes[0],
        &last.state.parts.nodes[0]
    ));
    assert!(Arc::ptr_eq(&first.state.positions, &last.state.positions));
    assert!(first.bytes < 2000, "{}", first.bytes);

    let size = BYTES / 10;
    for n in 0..30 {
        let before = next(&mut now, size, n);
        history.record(1000 + n as u64, "change text", before);
    }
    assert!(
        (9..=11).contains(&history.past.len()),
        "{}",
        history.past.len()
    );

    let steps = history.past.len();
    history.rename("mix", "@me/colors#mix");
    let mixers: HashSet<_> = (history.past.iter())
        .flat_map(|step| &step.state.parts.nodes)
        .filter(|node| node.id == "mix-3")
        .map(|node| (Arc::as_ptr(node), node.kind.clone()))
        .collect();
    assert_eq!(mixers.len(), 1);
    assert!(mixers.iter().all(|(_, kind)| kind == "@me/colors#mix"));
    assert_eq!(history.past.len(), steps);
}

#[test]
fn shortcuts_are_the_usual_ones() {
    let way = |keys: &str| Way::of(&Keystroke::parse(keys).unwrap());
    for keys in ["ctrl-z", "cmd-z"] {
        assert_eq!(way(keys), Some(Way::Undo));
    }
    for keys in ["ctrl-shift-z", "cmd-shift-z"] {
        assert_eq!(way(keys), Some(Way::Redo));
    }
    let y = (!cfg!(target_os = "macos")).then_some(Way::Redo);
    assert_eq!(way("ctrl-y"), y);
    for keys in ["z", "shift-z", "ctrl-alt-z", "y", "ctrl-shift-y"] {
        assert_eq!(way(keys), None, "{keys}");
    }
}
