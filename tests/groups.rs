use crate::{common::library_node, patience::until};
use gemma::{Endpoint, Engine, Error, Graph, GraphError, Interfaces, LiveGraph, Role, Shape};
use serde_json::{Value, json};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

const SUM: &str = "export default {
    inputs: { in: variadic(number()) }, outputs: { total: number() },
    execute: ({ inputs }) => ({ total: inputs.in.reduce((a, b) => a + (b ?? 0), 0) }),
}";
const LOUD: &str = "export default {
    inputs: { text: string() }, outputs: { text: string() },
    execute: ({ inputs }) => ({ text: (inputs.text ?? 'nothing').toUpperCase() }),
}";

const ABOVE: &str = "export default {
    inputs: { a: number(), b: number() }, outputs: { result: boolean() },
    execute: ({ inputs: { a, b } }) => ({ result: a > b }),
}";

const SENDER: &str = "export default {
    channel: 'transmits', inputs: { value: any() }, outputs: {},
    execute: () => ({}),
}";
const RECEIVER: &str = "export default {
    channel: 'receives', inputs: { value: any() }, outputs: { value: any() },
    execute: ({ inputs }) => ({ value: inputs.value ?? null }),
}";

fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("sum", SUM.to_owned()),
        ("loud", LOUD.to_owned()),
        ("relay", library_node("relay")),
        ("fixed", library_node("fixed")),
        ("now", library_node("now")),
        ("tally", library_node("tally")),
        ("delay", library_node("delay")),
        ("sender", SENDER.to_owned()),
        ("receiver", RECEIVER.to_owned()),
        ("above", ABOVE.to_owned()),
    ] {
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
}

#[test]
fn a_setting_makes_no_channel_by_its_name_alone() {
    let mut engine = Engine::new().unwrap();
    let node = "export default { config: { receives: 3 } }";
    let error = engine.register_at("board", node, None).unwrap_err();
    let error = error.to_string();
    assert!(error.contains(r#"channel: "receives""#), "{error}");
}

fn cable(text: &str) -> Value {
    let end = |text: &str| {
        let (node, port) = text.trim().rsplit_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let (from, to) = text.split_once('>').unwrap();
    json!({"from": end(from), "to": end(to)})
}

fn graph(nodes: &Value, cables: &[&str], groups: Value) -> Graph {
    let cables: Vec<_> = cables.iter().map(|text| cable(text)).collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": cables, "groups": groups}))
        .unwrap()
}

fn port(node: &str, port: &str) -> Endpoint {
    Endpoint {
        node: node.into(),
        port: port.into(),
    }
}

fn around(graph: &Graph, nodes: &Interfaces) -> Interfaces {
    graph.interfaces(&graph.routes().unwrap(), nodes)
}

fn number(value: f64) -> Value {
    json!({"value": value})
}

fn adders() -> Value {
    json!([
        {"id": "a", "kind": "fixed", "config": number(2.)},
        {"id": "b", "kind": "fixed", "config": number(30.)},
        {"id": "sum", "kind": "sum"},
        {"id": "twice", "kind": "sum"},
        {"id": "end", "kind": "relay"},
    ])
}

fn nested() -> Graph {
    graph(
        &adders(),
        &[
            "a.value > g.x",
            "b.value > g.y",
            "g/in.x > sum.in0",
            "g/in.y > sum.in1",
            "sum.total > h.total",
            "g/in.x > h.past",
            "h/in.total > twice.in0",
            "h/in.total > twice.in1",
            "h/in.past > h/out.past",
            "twice.total > h/out.twice",
            "h.twice > g/out.twice",
            "h.past > g/out.past",
            "g.twice > end.value",
        ],
        json!([
            {"id": "g", "name": "Adders", "members": ["sum", "h"],
             "inputs": ["x", "y"], "outputs": ["twice", "past"]},
            {"id": "h", "name": "Twice", "members": ["twice"],
             "inputs": ["total", "past"], "outputs": ["twice", "past"]},
        ]),
    )
}

#[tokio::test]
async fn cables_run_through_groups_as_if_they_were_not_there() {
    let mut engine = engine();
    let flat = graph(
        &adders(),
        &[
            "a.value > sum.in0",
            "b.value > sum.in1",
            "sum.total > twice.in0",
            "sum.total > twice.in1",
            "twice.total > end.value",
        ],
        json!([]),
    );
    let grouped = nested();
    let interfaces = engine.check(&flat).unwrap();
    assert_eq!(engine.check(&grouped).unwrap(), interfaces);
    let results = engine.compile(&flat).unwrap().run().unwrap();
    assert_eq!(results["end"]["value"], 64);
    assert_eq!(engine.compile(&grouped).unwrap().run().unwrap(), results);

    let mut air = nested();
    let waves = json!([
        {"id": "first", "kind": "receiver", "config": {"receives": "sum"}},
        {"id": "second", "kind": "receiver", "config": {"receives": "sum"}},
        {"id": "tower", "kind": "sender", "config": {"transmits": "sum"}},
        {"id": "late", "kind": "sender", "config": {"transmits": "sum"}},
    ]);
    air.nodes
        .extend(serde_json::from_value::<Vec<_>>(waves).unwrap());
    air.channels = serde_json::from_value(json!([
        {"id": "sum", "name": "Sum", "sender": "tower"},
    ]))
    .unwrap();
    air.groups[0].members.push("tower".into());
    air.groups[1].members.push("first".into());
    let wire = |text| serde_json::from_value(cable(text)).unwrap();
    air.connections
        .retain(|wire| !["twice", "end"].contains(&&*wire.to.node));
    let wires = [
        "sum.total > tower.value",
        "a.value > late.value",
        "first.value > twice.in0",
        "first.value > twice.in1",
        "second.value > end.value",
    ];
    air.connections.extend(wires.map(wire));
    let sent = engine.compile(&air).unwrap().run().unwrap();
    assert_eq!(sent["twice"], results["twice"]);
    assert_eq!(sent["end"]["value"], 32);
    for receiver in ["first", "second"] {
        let source = air.routes().unwrap();
        let source = source.source(&port(receiver, "value")).cloned();
        assert_eq!(source, Some(port("sum", "total")));
    }
    air.channels[0].sender = None;
    let sent = engine.compile(&air).unwrap().run().unwrap();
    assert_eq!(sent["second"]["value"], Value::Null);
    air.channels[0].sender = Some("late".into());
    air.connections.retain(|wire| wire.to.node != "late");
    air.connections.push(wire("second.value > late.value"));
    assert!(matches!(
        engine.compile(&air),
        Err(Error::Graph(GraphError::InstantFeedback(_)))
    ));

    let routes = grouped.routes().unwrap();
    for (from, source) in [
        (port("g", "twice"), port("twice", "total")),
        (port("g", "past"), port("a", "value")),
        (port("h/in", "past"), port("a", "value")),
        (port("sum", "total"), port("sum", "total")),
    ] {
        assert_eq!(routes.source(&from), Some(&source), "{from}");
    }
    let homes = ["a", "g", "sum", "h", "g/out", "twice", "h/in"].map(|id| routes.home(id));
    let expected = [
        None,
        None,
        Some("g"),
        Some("g"),
        Some("g"),
        Some("h"),
        Some("h"),
    ];
    assert_eq!(homes, expected);
    let mut inside = grouped.contents("g");
    inside.sort_unstable();
    assert_eq!(inside, ["h", "sum", "twice"]);

    let feeds = running(&grouped).feeds(&port("sum", "total")).unwrap();
    assert_eq!((feeds.seconds, feeds.sound), (None, false));
    let part = grouped.only(&feeds.nodes);
    let results = engine.compile(&part).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 32);
    assert!(results.keys().eq(["a", "b", "sum"]));
}

#[tokio::test]
async fn ports_have_the_types_of_the_nodes_at_the_other_end() {
    let mut engine = engine();
    let graph = graph(
        &json!([
            {"id": "a", "kind": "fixed"},
            {"id": "compare", "kind": "above"},
            {"id": "relay", "kind": "relay"},
            {"id": "loud", "kind": "loud"},
        ]),
        &[
            "a.value > g.number",
            "g/in.number > compare.a",
            "g/in.number > relay.value",
            "g/in.word > loud.text",
            "relay.value > g/out.number",
            "compare.result > g/out.open",
        ],
        json!([{"id": "g", "name": "G", "members": ["compare", "relay", "loud"],
            "inputs": ["number", "word", "spare"], "outputs": ["number", "open", "spare"]}]),
    );
    let nodes = engine.check(&graph).unwrap();
    let ports = around(&graph, &nodes);
    let nothing = Shape::Literal {
        literal: gemma::Literal::Null,
    };
    let inputs = &ports["g"].inputs;
    assert_eq!(inputs["number"], Shape::Number);
    assert_eq!(inputs["word"], Shape::String);
    assert_eq!(inputs["spare"], Shape::Any);
    assert_eq!(ports["g"].role("word"), Role::Required);
    assert_eq!(ports["g"].role("spare"), Role::Optional);
    assert_eq!(ports["g"].outputs["number"], Shape::Number);
    assert_eq!(ports["g"].outputs["spare"], nothing);
    assert_eq!(ports["g"].undecided, ["open".into()].into());
    assert_eq!(ports["g/in"].outputs["word"], nothing);
    assert!(Shape::String.accepts(&nothing));
    assert_eq!(ports["g/out"].inputs["number"], Shape::Any);
    assert!(ports["g/in"].inputs.is_empty() && ports["g/out"].outputs.is_empty());

    let mut graph = graph;
    graph.connections[4].from.port = "gone".into();
    assert!(matches!(
        engine.check(&graph),
        Err(Error::Graph(GraphError::UnknownOutput(from))) if from == port("relay", "gone")
    ));
}

fn running(graph: &Graph) -> LiveGraph {
    engine().live(graph).unwrap()
}

#[tokio::test]
async fn a_node_keeps_its_state_when_it_goes_into_a_group_and_comes_out() {
    let nodes = json!([
        {"id": "high", "kind": "above"},
        {"id": "later", "kind": "delay", "config": {"delay": 0.005}},
        {"id": "sum", "kind": "sum"},
        {"id": "one", "kind": "fixed", "config": number(1.)},
        {"id": "count", "kind": "tally"},
        {"id": "clock", "kind": "now"},
    ]);
    let mut flat = graph(
        &nodes,
        &[
            "one.value > sum.in0",
            "later.value > sum.in1",
            "sum.total > later.value",
            "clock.value > high.a",
            "one.value > high.b",
            "high.result > count.count",
        ],
        json!([]),
    );
    let mut grouped = graph(
        &nodes,
        &[
            "g/in.one > sum.in0",
            "one.value > g.one",
            "later.value > g.back",
            "g/in.back > sum.in1",
            "sum.total > g/out.total",
            "g.total > later.value",
            "clock.value > g.time",
            "g/in.time > high.a",
            "g/in.one > high.b",
            "high.result > count.count",
        ],
        json!([{"id": "g", "name": "G", "members": ["sum", "high", "count"],
            "inputs": ["one", "back", "time"], "outputs": ["total"]}]),
    );
    flat.simulation_hz = 1000;
    grouped.simulation_hz = flat.simulation_hz;
    let ids = ["sum", "count"].map(str::to_owned);
    let mut plain = running(&flat);
    let mut live = running(&flat);
    for (at, graph) in [
        (12, &grouped),
        (900, &flat),
        (1500, &grouped),
        (2100, &flat),
    ] {
        for live in [&mut plain, &mut live] {
            live.refresh_at(&ids, ms(at)).unwrap();
            assert!(live.errors().is_empty(), "{:?}", live.errors());
        }
        assert_eq!(live.results(), plain.results(), "at {at} ms");
        live.update(graph).unwrap();
    }
    assert_eq!(live.results()["count"]["value"], 1);
    assert!(live.results()["sum"]["total"].as_f64().unwrap() > 400.);
}

#[tokio::test]
async fn an_open_port_leaves_the_node_behind_it_unconnected() {
    let mut engine = engine();
    let nodes = json!([
        {"id": "sum", "kind": "sum"},
        {"id": "relay", "kind": "relay", "config": number(7.)},
        {"id": "end", "kind": "relay", "config": number(4.)},
        {"id": "a", "kind": "fixed", "config": number(3.)},
    ]);
    let groups = json!([{"id": "g", "name": "G", "members": ["sum", "relay"],
        "inputs": ["first", "second", "value"], "outputs": ["total", "open"]}]);
    let cables = [
        "g/in.first > sum.in0",
        "g/in.second > sum.in4",
        "g/in.value > relay.value",
        "sum.total > g/out.total",
        "g.open > end.value",
    ];
    let open = graph(&nodes, &cables, groups.clone());
    let ports = engine.check(&open).unwrap();
    assert_eq!(ports["sum"].variadic["in"].members, ["in0", "in4"]);
    assert_eq!(open.routes().unwrap().source(&port("g", "open")), None);
    let results = engine.compile(&open).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 0);
    assert_eq!(results["relay"]["value"], 7);
    assert_eq!(results["end"]["value"], 4);

    let fed = graph(
        &nodes,
        &[&cables[..], &["a.value > g.second", "a.value > g.value"]].concat(),
        groups.clone(),
    );
    let results = engine.compile(&fed).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 3);
    assert_eq!(results["relay"]["value"], 3);

    let lost = graph(&nodes, &["g/in.first > relay.gone"], groups);
    assert!(matches!(
        engine.check(&lost),
        Err(Error::Graph(GraphError::UnknownInput(to))) if to == port("relay", "gone")
    ));

    let behind = graph(
        &json!([{"id": "later", "kind": "delay"}, {"id": "loud", "kind": "loud"}]),
        &["g/in.text > later.value", "later.value > loud.text"],
        json!([{"id": "g", "name": "G", "members": ["later", "loud"], "inputs": ["text"]}]),
    );
    let results = engine.compile(&behind).unwrap().run().unwrap();
    assert_eq!(results["loud"]["text"], "NOTHING");
}

#[tokio::test]
async fn a_type_that_does_not_fit_names_the_nodes_at_the_ends() {
    let mut engine = engine();
    let graph = graph(
        &json!([{"id": "a", "kind": "above"}, {"id": "loud", "kind": "loud"}]),
        &["a.result > g.text", "g/in.text > loud.text"],
        json!([{"id": "g", "name": "G", "members": ["loud"], "inputs": ["text"]}]),
    );
    assert!(matches!(
        engine.check(&graph),
        Err(Error::Graph(GraphError::Mismatch { from, to, .. }))
            if from == port("a", "result") && to == port("loud", "text")
    ));
}

#[test]
fn a_file_cannot_hold_groups_that_make_no_sense() {
    let nodes = json!([{"id": "a", "kind": "relay"}, {"id": "b", "kind": "relay"}]);
    let error =
        |cables: &[&str], groups: Value| graph(&nodes, cables, groups).routes().unwrap_err();
    let group = |id: &str, members: &[&str]| json!({"id": id, "name": id, "members": members, "inputs": ["i"], "outputs": ["o"]});
    let one = || json!([group("g", &["a"])]);

    assert!(matches!(
        error(&[], json!([group("", &[])])),
        GraphError::EmptyId
    ));
    for groups in [
        json!([group("a", &[])]),
        json!([group("g", &[]), group("g", &[])]),
        json!([group("g", &[]), group("g/in", &[])]),
    ] {
        assert!(matches!(error(&[], groups), GraphError::DuplicateId(_)));
    }
    assert!(matches!(
        error(&[], json!([group("g", &["lost"])])),
        GraphError::UnknownNode(id) if id == "lost"
    ));
    let twice = json!({"id": "g", "name": "", "members": [], "outputs": ["o", "o"]});
    let blank = json!({"id": "g", "name": "", "members": [], "inputs": [" "]});
    for groups in [
        json!([group("g", &["a"]), group("h", &["a"])]),
        json!([group("g", &["a", "a"])]),
        json!([group("g", &["g/out"])]),
        json!([group("g", &["g"])]),
        json!([group("g", &["h"]), group("h", &["g", "a"])]),
        json!([twice]),
        json!([blank]),
    ] {
        let error = error(&[], groups);
        assert!(matches!(error, GraphError::Group(..)), "{error}");
    }
    for cable in ["a.value > b.value", "b.value > g/out.o", "g/in.i > b.value"] {
        assert!(
            matches!(error(&[cable], one()), GraphError::Crossing { .. }),
            "{cable}"
        );
    }
    for cable in ["b.value > g.lost", "a.value > g/in.i", "b.value > g.o"] {
        assert!(
            matches!(error(&[cable], one()), GraphError::UnknownInput(_)),
            "{cable}"
        );
    }
    for cable in ["g.lost > b.value", "g/out.o > a.value", "g.i > b.value"] {
        assert!(
            matches!(error(&[cable], one()), GraphError::UnknownOutput(_)),
            "{cable}"
        );
    }
    assert!(matches!(
        error(&["b.value > g.i", "b.value > g.i"], one()),
        GraphError::DuplicateInput(to) if to == port("g", "i")
    ));
    assert!(matches!(
        error(&["g/in.i > g/out.o", "g.o > g.i"], one()),
        GraphError::InstantFeedback(ids) if ids == ["g"]
    ));
}

#[test]
fn groups_are_saved_with_the_graph_and_leave_no_trace_without_them() {
    let graph = nested();
    let saved = serde_json::to_string(&graph).unwrap();
    assert_eq!(serde_json::from_str::<Graph>(&saved).unwrap(), graph);
    let mut plain = graph;
    plain.groups.clear();
    let saved = serde_json::to_value(&plain).unwrap();
    assert!(!saved.as_object().unwrap().contains_key("groups"));
}

#[test]
fn a_switch_on_the_panel_and_in_a_row_of_its_group_glides_and_comes_to_rest() {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(5)).unwrap();
    let switch = "export default { inputs: { on: input(boolean(), false) }, outputs: {}, display: () => [ui.select('on')] }";
    engine.register_at("switch", switch, None).unwrap();
    let nodes = json!([{"id": "n", "kind": "switch", "config": {"on": false}}]);
    let groups =
        json!([{"id": "g", "name": "g", "members": ["n"], "inputs": ["on"], "outputs": []}]);
    let mut graph = graph(&nodes, &["g/in.on > n.on"], groups);
    let mut live = engine.live(&graph).unwrap();
    let faces = json!({"n": [{"key": "on", "room": 300}]});
    let mut presenter = gemma::Presenter::default();
    presenter.motion = true;
    presenter.faces = faces.into();
    let mut moves = |live: &mut LiveGraph| {
        let draw = live.prepare_frame(&["n".into()], None, false, None);
        draw(&mut presenter).unwrap().transitioning
    };
    assert!(!moves(&mut live));
    graph.nodes[0].config.insert("on".into(), true.into());
    live.update(&graph).unwrap();
    assert!(moves(&mut live));
    until(|| !moves(&mut live));
}
