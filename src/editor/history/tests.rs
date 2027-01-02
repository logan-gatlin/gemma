use super::*;
use crate::editor::{
    catalog::Destination,
    document::Radio,
    sources::Paths,
    stash::{self, Fit, Goal, Saved},
    worker::{Edited, Reply},
    workspace::{Layout, Workspace},
};
use gemma_shared::Real as _;
use serde_json::json;

fn shelve(folder: &std::path::Path) -> Vec<Arc<Saved>> {
    for (name, hue, weight) in [("Blue", 240, 3), ("Red", 0, 5)] {
        let saved = json!({"main":"m", "nodes":{
            "c":{"kind":"color","values":{"hue":hue}},
            "m":{
                "kind":"mix",
                "inputs":{"color1":"c.color"},
                "values":{"weights":{"color0":weight}}
            }
        }});
        let place = folder.join("Variants/Mix").join(name);
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join("setup.json"), saved.to_string()).unwrap();
    }
    stash::list(folder, &[], &[])
}

struct Desk {
    folder: tempfile::TempDir,
    worker: Worker,
    events: UnboundedReceiver<Reply>,
    history: History,
    positions: HashMap<String, Pos>,
    order: Vec<String>,
    plugs: Vec<Socket>,
    film: Option<(f64, gemma::Exposure)>,
    note: Option<String>,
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
            order: vec![],
            plugs: vec![],
            film: None,
            note: None,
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
            order: &self.order,
            plugs: &self.plugs,
            film: self.film,
        };
        act(&mut self.history, &view)
    }

    fn take(&mut self, reply: Reply) {
        let mut trip = None;
        let mut save = false;
        if let Reply::Edited(
            edit @ Edited {
                snapshot,
                library,
                rewrite,
                note,
                error,
                moved,
                ..
            },
        ) = &reply
        {
            if let Some((from, to)) = moved.as_deref() {
                self.history.move_to(from, to, &self.worker);
            }
            save = error.is_none();
            if self.worker.travels() {
                trip = self.history.arrive(error.is_none(), rewrite.as_deref());
                self.note = note.as_ref().map(|note| note.text.clone());
            } else if error.is_none() {
                self.look(|history, view| history.record_edit(edit, view));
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
        self.error = self.worker.receive(reply).err().map(String::from);
        let known = &self.worker.snapshot.interfaces;
        if let Some(trip) = trip {
            let cards = Cards {
                positions: &mut self.positions,
                order: &mut self.order,
                plugs: &mut self.plugs,
                film: &mut self.film,
            };
            trip.place(known, cards);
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
        let layout = Layout::new(&self.positions, &self.order, &self.plugs, None);
        self.worker.save_workspace(layout);
    }

    fn ask(&mut self) {
        while let Some(way) = self.worker.departs() {
            let mut goal = self.look(|history, view| {
                let now = history.state(view);
                history.depart(way, now)
            });
            while goal.is_some()
                && let Some(way) = self.worker.departs_next()
                && let Some(further) = self.history.goes_on(way)
            {
                self.worker.joins_next();
                goal = Some(further);
            }
            self.worker.send_to(goal);
        }
        self.worker.request_view(vec![], None, None);
    }

    async fn hear(&mut self) {
        let reply = crate::patience::soon(self.events.next()).await.unwrap();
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
            &self.worker.snapshot.interfaces,
            &self.worker.unfinished,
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
        let path = self.folder.path().join("nodes").join(name);
        std::fs::write(path, source).unwrap();
    }

    fn kind(&self, stem: &str) -> Option<String> {
        let mut kinds = self.worker.library.iter();
        let kind = kinds.find(|(_, entry)| entry.listed && entry.stem == stem);
        kind.map(|(key, _)| key.clone())
    }
}

#[tokio::test]
async fn a_closed_input_opens_with_a_cable_and_closes_again() {
    let mut desk = Desk::new().await;
    let id = desk.add("number").await;
    let socket = Socket {
        endpoint: port(&id, "value"),
        input: true,
    };
    desk.plugs.push(socket.clone());
    let snapshot = &mut *desk.worker.snapshot;
    assert!(socket.shut(&desk.plugs, snapshot));
    snapshot.graph.connections.push(Connection::new(
        port("source", "out"),
        socket.endpoint.clone(),
    ));
    assert!(!socket.shut(&desk.plugs, snapshot));
    snapshot.graph.connections.pop();
    assert!(socket.shut(&desk.plugs, snapshot));
}

#[tokio::test]
async fn closed_ports_come_back_with_their_card_and_closing_one_is_a_step() {
    let mut desk = Desk::new().await;
    let id = desk.add("number").await;
    let plug = |input| Socket {
        endpoint: port(&id, "value"),
        input,
    };
    let (a, sum) = (plug(true), plug(false));
    for plug in [&a, &sum] {
        let step = desk.worker.begin_step();
        desk.look(|history, view| {
            let before = history.state(view);
            history.record(step, "toggle port", before);
        });
        desk.plugs.push(plug.clone());
        desk.save();
    }
    let saved = |desk: &Desk| {
        let file = std::fs::read(desk.folder.path().join("workspace.json")).unwrap();
        let file: Value = serde_json::from_slice(&file).unwrap();
        file["nodes"][&id]["closed"].as_array().map_or(0, Vec::len)
    };
    desk.settle().await;
    assert_eq!(saved(&desk), 2);

    desk.press([Edit::Delete(set([&id]))]).await;
    desk.plugs.clear();
    desk.go(Way::Undo).await;
    assert!(desk.plugs.contains(&a) && desk.plugs.contains(&sum));
    assert_eq!(saved(&desk), 2);

    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set([&id]));
    assert!(desk.plugs == [a.clone()]);
    desk.go(Way::Undo).await;
    assert!(desk.plugs.is_empty());
    assert_eq!(saved(&desk), 0);
    desk.go(Way::Redo).await;
    desk.go(Way::Redo).await;
    assert!(desk.plugs == [a, sum]);
    assert_eq!(desk.steps(), [3, 1]);
}

#[tokio::test]
async fn cards_carried_through_a_project_leave_its_redo() {
    let mut desk = Desk::new().await;
    desk.add("number").await;
    let two = desk.add("math").await;
    desk.go(Way::Undo).await;
    desk.history.lay_aside();
    desk.add("number").await;
    desk.go(Way::Undo).await;
    desk.history.forget_undone();
    desk.go(Way::Redo).await;
    assert!(desk.worker.snapshot.node(&two).is_some());
    assert_eq!(desk.steps(), [2, 0]);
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
    press!(Edit::Rename("mix-3".into(), "Dusk".into()));
    press!(Edit::OpenInput(port("mix-3", "color")));
    press!(Edit::Ticks(250));
    press!(Edit::Plug(
        Box::new(Edit::Add("compare".into(), Pos::default())),
        vec![WireSource::Output(port(&two, "result"))],
    ));
    let mut wires = desk.worker.snapshot.graph.connections.iter();
    assert!(wires.any(|wire| wire.from.node == two && wire.to.node.starts_with("compare")));
    desk.move_card(&two, pos(66., -22.));
    pictures.push(desk.picture());
    press!(Edit::Group(
        vec![one.clone(), two.clone()],
        Pos::default(),
        vec![],
        0
    ));
    let group = desk.worker.snapshot.graph.groups[0].clone();
    press!(Edit::Independent(group.id.clone()));
    press!(Edit::Rename(group.id.clone(), "Sum".into()));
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
        json!(serde_json::from_str::<gemma::Graph>(&text).unwrap())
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
    let free = Socket {
        endpoint: port("mix-3", "color1"),
        input: true,
    };
    desk.press([
        Edit::Disconnect(free),
        Edit::Group(cards, Pos::default(), vec![], 0),
    ])
    .await;
    let group = desk.worker.snapshot.graph.groups[0].id.clone();
    let mut pictures = vec![desk.picture()];
    let mut brought = vec![desk.worker.snapshot.brought.clone()];
    let fit = |saved: &Arc<Saved>, goal| {
        let saved = saved.clone();
        Edit::Fit(Box::new(Fit { saved, goal }))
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
        brought.push(desk.worker.snapshot.brought.clone());
    }
    let sizes: Vec<_> = brought.iter().map(BTreeMap::len).collect();
    assert_eq!(sizes, [0, 1, 1, 1, 2, 3]);
    let members = |picture: &(Value, HashMap<String, Pos>)| {
        let members = &picture.0["nodes"][&group]["nodes"];
        members.as_object().unwrap().len()
    };
    let sizes: Vec<_> = pictures.iter().map(members).collect();
    assert_eq!(sizes, [2, 3, 3, 3, 5, 6]);
    assert_eq!(desk.steps(), [6, 0]);
    let states = pictures.iter().zip(&brought);
    for (picture, brought) in states.clone().rev().skip(1) {
        desk.go(Way::Undo).await;
        assert_eq!(desk.picture(), *picture);
        assert_eq!(desk.worker.snapshot.brought, *brought);
    }
    for (picture, brought) in states.skip(1) {
        desk.go(Way::Redo).await;
        assert_eq!(desk.picture(), *picture);
        assert_eq!(desk.worker.snapshot.brought, *brought);
    }
}

#[tokio::test]
async fn a_group_lands_on_the_end_of_a_cable() {
    let mut desk = Desk::new().await;
    let shelf = desk.folder.path().join("shelf");
    let place = shelf.join("Groups/Shade");
    let saved = json!({"main":"g", "nodes":{"g":{
        "name":"Shade", "inputs":{"Light":null}, "nodes":{
            "m":{"kind":"mix", "inputs":{"color0":"in.Light"}}
        }
    }}});
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join("setup.json"), saved.to_string()).unwrap();
    let saved = stash::list(&shelf, &[], &[]).remove(0);
    let goal = Goal::Add {
        canvas: None,
        kind: String::new(),
        at: Default::default(),
    };
    let fit = Edit::Fit(Box::new(Fit { saved, goal }));
    let from = port("color-2", "color");
    let from = WireSource::Output(from);
    desk.press([Edit::Plug(Box::new(fit), vec![from])]).await;
    let graph = &desk.worker.snapshot.graph;
    let end = port(&graph.groups[0].id, "Light");
    assert!(graph.connections.iter().any(|wire| wire.to == end));
}

#[tokio::test]
async fn undos_that_wait_are_one_change_and_stay_steps() {
    let mut desk = Desk::new().await;
    let id = desk.add("number").await;
    let mut pictures = vec![desk.picture()];
    for value in 1..=4 {
        let values = Values::from_iter([("value".into(), json!(value))]);
        let id = id.clone();
        let scrub = None;
        desk.press([Edit::Set { id, values, scrub }]).await;
        pictures.push(desk.picture());
    }
    let travel = async |desk: &mut Desk, ways: &[Way]| {
        for way in ways {
            desk.worker.begin_step();
            desk.worker.queue(Edit::Travel(*way, None));
        }
        desk.ask();
        assert!(!desk.worker.waits());
        desk.settle().await;
        assert_eq!(desk.error, None);
    };
    travel(&mut desk, &[Way::Undo; 3]).await;
    assert!(desk.picture() == pictures[1]);
    assert_eq!(desk.steps(), [2, 3]);
    travel(&mut desk, &[Way::Redo, Way::Redo, Way::Undo]).await;
    assert!(desk.picture() == pictures[2]);
    assert_eq!(desk.steps(), [3, 2]);
    desk.go(Way::Redo).await;
    assert!(desk.picture() == pictures[3]);

    let now = desk.look(|history, view| history.state(view));
    assert!(desk.history.depart(Way::Undo, now).is_some());
    assert!(desk.history.goes_on(Way::Undo).is_some());
    assert!(desk.history.arrive(false, None).is_none());
    assert_eq!(desk.steps(), [4, 1]);
    desk.go(Way::Undo).await;
    assert!(desk.picture() == pictures[2]);
}

#[tokio::test]
async fn undo_brings_back_which_card_lies_on_top() {
    let mut desk = Desk::new().await;
    let order = desk.order.clone();
    desk.move_card("mix-3", pos(22., 0.));
    desk.order.reverse();
    desk.go(Way::Undo).await;
    assert_eq!(desk.order, order);
}

#[tokio::test]
async fn dragging_fields_and_resetting_a_constructor_argument_are_separate_steps() {
    let mut desk = Desk::new().await;
    desk.write(
        "gain.js",
        r#"
import { field, plate } from "@gemma/ui"
export default class Gain {
    static test = 'args scale:number; fields amount:number bias:number(0,20); in amount; out result:number';
    constructor(scale = 3) { this.scale = scale }
    amount = 2
    bias = 3
    display() { return plate(field("amount"), field("scale"), field("bias")) }
    execute({ amount }) { return { result: this.scale * amount + this.bias }; }
}"#,
    );
    desk.until(|desk| desk.kind("gain").is_some()).await;
    let kind = desk.kind("gain").unwrap();
    let id = desk.add(&kind).await;
    let scale = |desk: &Desk| {
        desk.worker
            .snapshot
            .node(&id)
            .unwrap()
            .args
            .get("scale")
            .cloned()
    };
    desk.worker.begin_step();
    desk.worker
        .set(&id, Values::from([("amount".into(), json!(5))]));
    desk.settle().await;
    desk.worker.begin_step();
    desk.worker.begin_drag(&id);
    for n in [4, 7, 11] {
        desk.worker.drag_field(&id, "scale", json!(n));
        desk.settle().await;
    }
    assert!(desk.worker.end_drags(None));
    assert!(desk.history.finish_drag(&desk.worker));
    assert_eq!(scale(&desk), Some(json!(11)));
    desk.press([Edit::ResetArgument(crate::editor::controls::Target::new(
        &id, "scale",
    ))])
    .await;
    assert_eq!(scale(&desk), None);
    desk.go(Way::Undo).await;
    assert_eq!(scale(&desk), Some(json!(11)));
    desk.go(Way::Undo).await;
    assert_eq!(scale(&desk), None);
    assert_eq!(desk.setting(&id, "amount"), json!(5));
    desk.go(Way::Redo).await;
    assert_eq!(scale(&desk), Some(json!(11)));
    assert!(
        !desk
            .worker
            .snapshot
            .node(&id)
            .unwrap()
            .config
            .contains_key("scale")
    );
    desk.worker.begin_step();
    desk.worker.begin_drag(&id);
    for n in [4, 7, 11] {
        desk.worker.drag_field(&id, "bias", json!(n));
        desk.settle().await;
    }
    assert!(desk.worker.end_drags(None));
    assert!(desk.history.finish_drag(&desk.worker));
    assert_eq!(desk.setting(&id, "bias"), json!(11));
    desk.go(Way::Undo).await;
    assert!(
        !desk
            .worker
            .snapshot
            .node(&id)
            .unwrap()
            .config
            .contains_key("bias")
    );
    assert_eq!(scale(&desk), Some(json!(11)));
}

#[tokio::test]
async fn one_press_is_one_step_and_what_changes_nothing_is_none() {
    let value = |value: i64| Values::from([("value".into(), json!(value))]);
    let mut desk = Desk::new().await;
    let number = desk.add("number").await;
    let button = desk.add("button").await;

    desk.worker.begin_step();
    desk.worker.begin_drag(&number);
    for n in 1..=30 {
        desk.worker.drag_field(&number, "value", json!(n));
        if n % 10 == 0 {
            desk.settle().await;
        }
    }
    assert!(desk.worker.end_drags(None));
    assert!(desk.history.finish_drag(&desk.worker));
    assert_eq!(desk.steps(), [3, 0]);
    desk.worker.begin_step();
    desk.worker.begin_drag(&number);
    for n in [31, 32, 30] {
        desk.worker.drag_field(&number, "value", json!(n));
        desk.settle().await;
    }
    assert!(!desk.worker.end_drags(None));
    assert!(!desk.history.finish_drag(&desk.worker));
    desk.worker.begin_step();
    desk.worker.begin_drag(&button);
    desk.worker.drag_field(&button, "pressed", json!(true));
    desk.settle().await;
    assert_eq!(desk.setting(&button, "pressed"), json!(true));
    desk.worker.drag_field(&button, "pressed", json!(false));
    desk.settle().await;
    assert!(!desk.worker.end_drags(None));
    assert!(!desk.history.finish_drag(&desk.worker));
    assert!(
        !desk
            .worker
            .snapshot
            .node(&button)
            .unwrap()
            .config
            .contains_key("pressed")
    );
    assert_eq!(desk.steps(), [3, 0]);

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

    let step = desk.worker.begin_step();
    desk.worker.set(&number, value(7));
    desk.settle().await;
    desk.worker.begin_step();
    desk.worker
        .within(step, |worker| worker.set(&number, value(8)));
    desk.settle().await;
    desk.go(Way::Undo).await;
    assert_eq!(desk.setting(&number, "value"), json!(6));
}

#[tokio::test]
async fn a_step_fits_the_code_that_the_nodes_have_now() {
    let gauge = |first: &str, output: &str| {
        format!(
            "export default class {{
                {first} = 1;
                kept = 1;
                static test = 'fields {first}:number kept:number; in {first} kept; out {output}:number';
                execute() {{ return {{ {output}: 1 }}; }}
            }}"
        )
    };
    let mut desk = Desk::new().await;
    desk.write("gauge.js", &gauge("old", "x"));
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
    let check = |desk: &Desk, fits: bool| {
        assert_eq!(desk.error, None);
        assert_eq!(desk.setting(&id, "old"), json!(2));
        assert_eq!(desk.setting(&id, "kept"), json!(3));
        let snapshot = &desk.worker.snapshot;
        let mut wires = snapshot.graph.connections.iter();
        assert!(wires.any(|wire| wire.from.node == id));
        let spec = &snapshot.interfaces[&id];
        assert_eq!(spec.inputs.contains_key("old"), fits);
        assert_ne!(spec.covers(false, "x"), fits);
    };
    desk.write("gauge.js", &gauge("next", "y"));
    desk.until(|desk| next(desk, &kind)).await;
    assert_eq!(desk.steps(), steps);
    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set([&id]));
    check(&desk, false);
    desk.go(Way::Redo).await;
    desk.go(Way::Undo).await;
    check(&desk, false);
    let kind = desk.kind("gauge").unwrap();
    desk.write("gauge.js", &gauge("old", "x"));
    desk.until(|desk| next(desk, &kind)).await;
    check(&desk, true);
    assert_eq!(desk.steps(), [steps[0] - 1, 1]);

    desk.go(Way::Redo).await;
    std::fs::remove_file(desk.folder.path().join("nodes/gauge.js")).unwrap();
    desk.until(|desk| desk.kind("gauge").is_none()).await;
    desk.go(Way::Undo).await;
    check(&desk, true);
    desk.write("gauge.js", &gauge("old", "x"));
    desk.until(|desk| desk.kind("gauge").is_some()).await;
    check(&desk, true);
}

#[tokio::test]
async fn cards_go_back_to_their_places() {
    let mut desk = Desk::new().await;
    let start = desk.positions.clone();
    desk.move_card("color-1", pos(44., 88.));
    desk.press([Edit::Delete(set(["color-2"]))]).await;
    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set(["color-2"]));
    assert_eq!(desk.changes.ends, set(["mix-3"]));
    assert_eq!(desk.positions["color-2"], start["color-2"]);
    assert_eq!(desk.order.len(), 3);
    desk.go(Way::Undo).await;
    assert_eq!(desk.changes.cards, set(["color-1"]));
    assert_eq!(desk.positions, start);
    desk.go(Way::Redo).await;
    desk.go(Way::Redo).await;
    assert_eq!(desk.changes.gone, set(["color-2"]));
    assert_eq!(desk.positions["color-1"], start["color-1"] + pos(44., 88.));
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
        new.args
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

#[tokio::test]
async fn undoing_a_request_takes_back_the_card_and_its_new_file() {
    let (folder, paths) = Paths::bare();
    let mut desk = Desk::at(folder, paths).await;
    let code = r#"export default class { static meta = { name: "Pulse" }; execute() {} }"#;
    desk.press([Edit::Publish(Destination::New, code.into())])
        .await;
    let path = desk.folder.path().join("nodes/pulse.ts");
    assert!(path.exists());
    let id = desk.add(&desk.kind("pulse").unwrap()).await;
    desk.history
        .group_request(None, desk.history.position()[0])
        .unwrap();
    desk.go(Way::Undo).await;
    assert!(desk.worker.snapshot.node(&id).is_none() && !path.exists());
    desk.go(Way::Redo).await;
    assert!(desk.worker.snapshot.node(&id).is_some());
    assert_eq!(std::fs::read_to_string(path).unwrap(), code);
}

#[tokio::test]
async fn code_goes_back_and_forth_but_never_over_what_others_wrote() {
    let mut desk = Desk::new().await;
    let id = desk.add("number").await;
    let path = desk.folder.path().join("nodes/number.js");
    let read = || std::fs::read_to_string(&path).unwrap();
    let old = read();
    let new = old.replacen("Number", "Figure", 1);
    assert_ne!(old, new);
    let dest = Destination::File {
        path: path.clone(),
        expected: Some(old.as_str().into()),
    };
    desk.press([Edit::Publish(dest, new.clone())]).await;
    desk.go(Way::Undo).await;
    assert_eq!(read(), old);
    desk.go(Way::Redo).await;
    assert_eq!(read(), new);

    let theirs = new.replacen("Figure", "Digit", 1);
    std::fs::write(&path, &theirs).unwrap();
    desk.go(Way::Undo).await;
    assert_eq!((read(), desk.error.take()), (theirs, None));
    assert!(desk.note.take().unwrap().contains("changed outside"));
    desk.go(Way::Undo).await;
    assert!(!desk.worker.snapshot.interfaces.contains_key(&id));
}

#[tokio::test]
async fn undo_after_a_copy_still_finds_the_files_that_stayed() {
    let home = crate::editor::projects::home::tests::shared();
    let mut desk = Desk::new().await;
    let root = desk.folder.path().real().unwrap();
    std::fs::create_dir(root.join(".private")).unwrap();
    let source = r#"export default class {
        static meta = { name: "Page" };
        static test = 'args file:address(.txt); out file:string';
        constructor(file = "") { this.file = file; }
        execute() { return { file: this.file }; }
    }"#;
    desk.write("page.js", source);
    desk.until(|desk| desk.kind("page").is_some()).await;
    let page = desk.add(&desk.kind("page").unwrap()).await;
    for file in [".private/a.txt", ".private/b.txt"] {
        std::fs::write(root.join(file), file).unwrap();
        desk.press([Edit::Set {
            id: page.clone(),
            values: [("file".into(), json!(file))].into(),
            scrub: None,
        }])
        .await;
    }
    desk.press([Edit::Delete(set([&page]))]).await;
    let steps = desk.steps();
    desk.worker.save_as(
        crate::editor::files::Put::new(crate::editor::files::Ware::Project, home.join("Undone")),
        Layout::default(),
    );
    desk.until(|desk| desk.worker.snapshot.project.root == home.join("Undone"))
        .await;
    desk.settle().await;
    assert_eq!(desk.steps(), steps);
    for file in ["b.txt", "a.txt"] {
        desk.go(Way::Undo).await;
        let file = root.join(".private").join(file);
        assert_eq!(
            desk.worker.snapshot.node(&page).unwrap().args["file"],
            json!(file)
        );
    }
}

#[test]
fn changing_the_sign_of_zero_is_not_an_edit() {
    let library = Library::default();
    let parts = |zero: f64, like: Option<&Parts>| {
        let node = json!({"nodes": {"n": {"kind": "number", "values": {"value": [zero]}}}});
        let graph: Graph = serde_json::from_value(node).unwrap();
        Parts::of(&graph, &[].into(), &library, like)
    };
    let below = parts(-0., None);
    assert!(below == parts(-0., Some(&below)));
    let above = parts(0., Some(&below));
    assert!(below == above);
    let value = above.nodes[0].config["value"][0].as_f64().unwrap();
    assert!(value.is_sign_positive());
}

#[tokio::test]
async fn undoing_a_new_channel_keeps_the_words_typed_just_before() {
    let mut desk = Desk::new().await;
    desk.press([Edit::Radio(Radio::New(None))]).await;
    let mut told = desk.worker.snapshot.graph.channels[0].clone();
    told.description = "remember".into();
    desk.worker.begin_step();
    let tell = Radio::Tell(told.name.clone(), Box::new(told.clone()));
    desk.worker.queue_apart(Edit::Radio(tell));
    desk.worker.queue(Edit::Radio(Radio::New(None)));
    desk.settle().await;
    assert_eq!(desk.worker.snapshot.graph.channels.len(), 2);
    desk.go(Way::Undo).await;
    assert_eq!(desk.worker.snapshot.graph.channels[..], [told]);
}
