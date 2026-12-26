use crate::{
    common::{cable, library_node, wired},
    patience::until,
};
use gemma::{
    Connection, Endpoint, Engine, Error, Graph, GraphError, Interfaces, LiveGraph, NodeGroup, Role,
    Shape,
};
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

fn joint(text: &str) -> Connection {
    let (from, to) = text.split_once('>').unwrap();
    cable(from, to)
}

fn group(id: &str, members: &[&str], inputs: &[&str], outputs: &[&str]) -> NodeGroup {
    let [members, inputs, outputs] =
        [members, inputs, outputs].map(|names| names.iter().map(ToString::to_string).collect());
    NodeGroup {
        id: id.into(),
        name: id.into(),
        members,
        inputs,
        outputs,
    }
}

fn graph(nodes: &Value, cables: &[&str], groups: &[NodeGroup]) -> Graph {
    let cables = cables.iter().map(|text| joint(text));
    Graph {
        groups: groups.to_vec(),
        ..wired(nodes.clone(), cables)
    }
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
    json!({
        "a":{"kind":"fixed","settings":number(2.)},
        "b":{"kind":"fixed","settings":number(30.)},
        "sum":{"kind":"sum"},
        "twice":{"kind":"sum"},
        "end":{"kind":"relay"}
    })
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
        &[
            group("g", &["sum", "h"], &["x", "y"], &["twice", "past"]),
            group("h", &["twice"], &["total", "past"], &["twice", "past"]),
        ],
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
        &[],
    );
    let grouped = nested();
    let interfaces = engine.check(&flat).unwrap();
    assert_eq!(engine.check(&grouped).unwrap(), interfaces);
    let results = engine.compile(&flat).unwrap().run().unwrap();
    assert_eq!(results["end"]["value"], 64);
    assert_eq!(engine.compile(&grouped).unwrap().run().unwrap(), results);

    let mut air = nested();
    let waves = json!({
        "first":{"kind":"receiver","settings":{"receives":"sum"}},
        "second":{"kind":"receiver","settings":{"receives":"sum"}},
        "late":{"kind":"sender","settings":{"transmits":"sum"}},
        "tower":{"kind":"sender","settings":{"transmits":"sum"}}
    });
    air.nodes.splice(0..0, wired(waves, []).nodes);
    air.groups[0].members.push("tower".into());
    air.groups[1].members.push("first".into());
    air.connections
        .retain(|wire| !["twice", "end"].contains(&&*wire.to.node));
    let wires = [
        "sum.total > tower.value",
        "a.value > late.value",
        "first.value > twice.in0",
        "first.value > twice.in1",
        "second.value > end.value",
    ];
    air.connections.extend(wires.map(joint));
    let sent = engine.compile(&air).unwrap().run().unwrap();
    assert_eq!(sent["twice"], results["twice"]);
    assert_eq!(sent["end"]["value"], 32);
    for receiver in ["first", "second"] {
        let source = air.routes().unwrap();
        let source = source.source(&port(receiver, "value")).cloned();
        assert_eq!(source, Some(port("sum", "total")));
    }
    for sender in &mut air.nodes[2..4] {
        sender.retune(|_| None);
    }
    let sent = engine.compile(&air).unwrap().run().unwrap();
    assert_eq!(sent["second"]["value"], Value::Null);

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
        &json!({
            "a":{"kind":"fixed"},
            "compare":{"kind":"above"},
            "relay":{"kind":"relay"},
            "loud":{"kind":"loud"}
        }),
        &[
            "a.value > g.number",
            "g/in.number > compare.a",
            "g/in.number > relay.value",
            "g/in.word > loud.text",
            "relay.value > g/out.number",
            "compare.result > g/out.open",
        ],
        &[group(
            "g",
            &["compare", "relay", "loud"],
            &["number", "word", "spare"],
            &["number", "open", "spare"],
        )],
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
    let nodes = json!({
        "high":{"kind":"above"},
        "later":{"kind":"delay","settings":{"delay":0.004}},
        "sum":{"kind":"sum"},
        "one":{"kind":"fixed","settings":number(1.)},
        "count":{"kind":"tally"},
        "clock":{"kind":"now"}
    });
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
        &[],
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
        &[group(
            "g",
            &["sum", "high", "count"],
            &["one", "back", "time"],
            &["total"],
        )],
    );
    flat.ticks = 1000;
    grouped.ticks = flat.ticks;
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
    let nodes = json!({
        "sum":{"kind":"sum"},
        "relay":{"kind":"relay","settings":number(7.)},
        "end":{"kind":"relay","settings":number(4.)},
        "a":{"kind":"fixed","settings":number(3.)}
    });
    let groups = [group(
        "g",
        &["sum", "relay"],
        &["first", "second", "value"],
        &["total", "open"],
    )];
    let cables = [
        "g/in.first > sum.in0",
        "g/in.second > sum.in4",
        "g/in.value > relay.value",
        "sum.total > g/out.total",
        "g.open > end.value",
    ];
    let open = graph(&nodes, &cables, &groups);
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
        &groups,
    );
    let results = engine.compile(&fed).unwrap().run().unwrap();
    assert_eq!(results["sum"]["total"], 3);
    assert_eq!(results["relay"]["value"], 3);

    let lost = graph(&nodes, &["g/in.first > relay.gone"], &groups);
    assert!(matches!(
        engine.check(&lost),
        Err(Error::Graph(GraphError::UnknownInput(to))) if to == port("relay", "gone")
    ));

    let behind = graph(
        &json!({"later":{"kind":"delay"},"loud":{"kind":"loud"}}),
        &["g/in.text > later.value", "later.value > loud.text"],
        &[group("g", &["later", "loud"], &["text"], &[])],
    );
    let results = engine.compile(&behind).unwrap().run().unwrap();
    assert_eq!(results["loud"]["text"], "NOTHING");
}

#[tokio::test]
async fn a_type_that_does_not_fit_names_the_nodes_at_the_ends() {
    let mut engine = engine();
    let graph = graph(
        &json!({"a":{"kind":"above"},"loud":{"kind":"loud"}}),
        &["a.result > g.text", "g/in.text > loud.text"],
        &[group("g", &["loud"], &["text"], &[])],
    );
    assert!(matches!(
        engine.check(&graph),
        Err(Error::Graph(GraphError::Mismatch { from, to, .. }))
            if from == port("a", "result") && to == port("loud", "text")
    ));
}

#[test]
fn a_file_cannot_hold_groups_that_make_no_sense() {
    let nodes = json!({"a":{"kind":"relay"},"b":{"kind":"relay"}});
    let error =
        |cables: &[&str], groups: &[NodeGroup]| graph(&nodes, cables, groups).routes().unwrap_err();
    let pack = |id: &str, members: &[&str]| group(id, members, &["i"], &["o"]);
    let one = [pack("g", &["a"])];

    assert!(matches!(error(&[], &[pack("", &[])]), GraphError::EmptyId));
    for groups in [
        vec![pack("a", &[])],
        vec![pack("g", &[]), pack("g", &[])],
        vec![pack("g", &[]), pack("g/in", &[])],
    ] {
        assert!(matches!(error(&[], &groups), GraphError::DuplicateId(_)));
    }
    assert!(matches!(
        error(&[], &[pack("g", &["lost"])]),
        GraphError::UnknownNode(id) if id == "lost"
    ));
    for groups in [
        vec![pack("g", &["a"]), pack("h", &["a"])],
        vec![pack("g", &["a", "a"])],
        vec![pack("g", &["g/out"])],
        vec![pack("g", &["g"])],
        vec![pack("g", &["h"]), pack("h", &["g", "a"])],
        vec![group("g", &[], &[], &["o", "o"])],
        vec![group("g", &[], &[" "], &[])],
    ] {
        let error = error(&[], &groups);
        assert!(matches!(error, GraphError::Group(..)), "{error}");
    }
    for cable in ["a.value > b.value", "b.value > g/out.o", "g/in.i > b.value"] {
        assert!(
            matches!(error(&[cable], &one), GraphError::Crossing { .. }),
            "{cable}"
        );
    }
    for cable in ["b.value > g.lost", "a.value > g/in.i", "b.value > g.o"] {
        assert!(
            matches!(error(&[cable], &one), GraphError::UnknownInput(_)),
            "{cable}"
        );
    }
    for cable in ["g.lost > b.value", "g/out.o > a.value", "g.i > b.value"] {
        assert!(
            matches!(error(&[cable], &one), GraphError::UnknownOutput(_)),
            "{cable}"
        );
    }
    assert!(matches!(
        error(&["b.value > g.i", "b.value > g.i"], &one),
        GraphError::DuplicateInput(to) if to == port("g", "i")
    ));
}

#[test]
fn groups_are_saved_with_the_graph() {
    let graph = nested();
    let saved = serde_json::to_string(&graph).unwrap();
    assert!(serde_json::from_str::<Graph>(&saved).unwrap().same(&graph));
}

#[test]
fn a_switch_on_the_panel_and_in_a_row_of_its_group_glides_and_comes_to_rest() {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(5)).unwrap();
    let switch = "export default { inputs: { on: input(boolean(), false) }, outputs: {}, display: () => [ui.select('on')] }";
    engine.register_at("switch", switch, None).unwrap();
    let nodes = json!({"n":{"kind":"switch","settings":{"on":false}}});
    let groups = [group("g", &["n"], &["on"], &[])];
    let mut graph = graph(&nodes, &["g/in.on > n.on"], &groups);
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
