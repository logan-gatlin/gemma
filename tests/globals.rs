mod common;

use std::time::Duration;

use common::library_node;
use gemma::{Engine, Graph, Project};
use serde_json::{Value, json};

const CLOCK: &str = "@gemma/motion#clock";
const NUMBER: &str = "@gemma/basics#number";
const DELAY: &str = "@gemma/signals#delay";

fn open(file: Value) -> Graph {
    serde_json::from_value(file).unwrap()
}

fn cables(graph: &Graph) -> Vec<String> {
    let wires = graph.connections.iter();
    wires.map(|w| format!("{} > {}", w.from, w.to)).collect()
}

#[tokio::test]
async fn each_name_becomes_a_cable_to_every_input_that_used_it() {
    let graph = open(json!({
        "nodes":[
            {"id":"level","kind":NUMBER,"config":{"value":4}},
            {"id":"flag","kind":NUMBER,"config":{"value":5}},
            {"id":"a","kind":"relay"},
            {"id":"b","kind":"relay","config":{"value":6}},
            {"id":"wired","kind":DELAY},
            {"id":"local","kind":"relay","config":{"value":7}},
            {"id":"lost","kind":"relay","config":{"value":8}}
        ],
        "globals":{
            "Level":{"node":"level","port":"value"},
            "One":{"node":"flag","port":"value"},
            "Spare":{"node":"a","port":"value"}
        },
        "bindings":{
            "a":{"value":"Level"}, "b":{"value":"Level"}, "wired":{"value":"Level","ms":"One"},
            "local":{"value":null}, "lost":{"value":"Nowhere"}
        },
        "connections":[{"from":{"node":"flag","port":"value"},"to":{"node":"wired","port":"value"}}]
    }));
    assert_eq!(
        cables(&graph),
        [
            "flag.value > wired.value",
            "level.value > a.value",
            "level.value > b.value",
            "flag.value > wired.ms",
        ]
    );
    assert_eq!(
        graph.notes,
        [
            "lost.value used the name Nowhere, but no output had it.",
            "The name Level is gone. 2 cables from level.value take its place.",
            "The name One is gone. A cable from flag.value takes its place.",
            "The name Spare is gone. It stood for a.value.",
        ]
    );
    assert_eq!(graph.nodes[5].config["value"], 7);
    assert_eq!(graph.nodes[6].config["value"], 8);

    let saved = serde_json::to_value(&graph).unwrap();
    let fields: Vec<_> = saved.as_object().unwrap().keys().collect();
    assert_eq!(fields, ["nodes", "connections"]);
    let again = open(saved);
    assert!(again.notes.is_empty());
    assert_eq!(again.nodes, graph.nodes);
    assert_eq!(again.connections, graph.connections);

    let mut engine = Engine::new().unwrap();
    for kind in [NUMBER, DELAY, "relay"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let values = engine
        .compile(&graph)
        .unwrap()
        .run_at(Duration::from_millis(20))
        .unwrap();
    for (id, value) in [("a", 4), ("b", 4), ("wired", 5), ("local", 7), ("lost", 8)] {
        assert_eq!(values[id]["value"], value, "{id}");
    }
}

#[tokio::test]
async fn time_becomes_one_clock_that_every_input_shares() {
    let mut graph = open(json!({
        "simulation_hz":60,
        "nodes":[
            {"id":"clock","kind":DELAY,"config":{"ms":0}},
            {"id":"b","kind":DELAY,"config":{"ms":0}}
        ],
        "bindings":{"clock":{"value":"Time"},"b":{"value":"Time"}}
    }));
    assert_eq!(graph.nodes[2].id, "clock_");
    assert_eq!(graph.nodes[2].kind, CLOCK);
    assert_eq!(
        cables(&graph),
        ["clock_.value > b.value", "clock_.value > clock.value"]
    );
    assert_eq!(
        std::mem::take(&mut graph.notes),
        ["The name Time is gone. 2 cables from clock_.value take its place."]
    );
    assert_eq!(open(json!(graph)), graph);

    let mut engine = Engine::new().unwrap();
    for kind in [CLOCK, DELAY] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let mut plan = engine.compile(&graph).unwrap();
    let values = plan.run_at(Duration::from_millis(1500)).unwrap();
    assert_eq!(values["b"]["value"].as_f64(), Some(1.5));

    let graph = open(json!({
        "nodes":[
            {"id":"mine","kind":CLOCK},
            {"id":"b","kind":DELAY,"config":{"ms":0}}
        ],
        "bindings":{"b":{"value":"Time"}}
    }));
    assert_eq!(graph.nodes.len(), 2);
    assert_eq!(cables(&graph), ["mine.value > b.value"]);
}

#[test]
fn pulses_lose_their_time_input_and_tell_what_it_did() {
    for kind in [
        "@gemma/signals#pulse",
        "@gemma/motion#pulse",
        "@gemma/signals#pulse-window",
    ] {
        let graph = open(json!({
            "nodes":[
                {"id":"n","kind":NUMBER},{"id":"clock","kind":CLOCK},
                {"id":"plain","kind":kind},{"id":"time","kind":kind},{"id":"ticks","kind":kind},
                {"id":"cable","kind":kind},{"id":"held","kind":kind,"config":{"time":2.5}},
                {"id":"rest","kind":kind},{"id":"named","kind":kind},{"id":"lost","kind":kind}
            ],
            "globals":{"Phase":{"node":"n","port":"value"}},
            "bindings":{
                "time":{"time":"Time"}, "cable":{"time":"Time"}, "held":{"time":null},
                "rest":{"time":null}, "named":{"time":"Phase"}, "lost":{"time":"Gone"}
            },
            "connections":[
                {"from":{"node":"clock","port":"value"},"to":{"node":"ticks","port":"time"}},
                {"from":{"node":"n","port":"value"},"to":{"node":"cable","port":"time"}}
            ]
        }));
        let note = |id: &str, before: &str| {
            if kind == "@gemma/signals#pulse-window" {
                format!(
                    "{id} now uses Time for the alarm preset. Its old clock override was removed. {before}"
                )
            } else {
                format!("{id} has no time input anymore. It follows the simulation. {before}")
            }
        };
        assert_eq!(
            graph.notes,
            [
                note("cable", "The cable came from n.value."),
                note("held", "It was held at 2.5 s."),
                note("rest", "It was held at 0 s."),
                note("named", "It used the name Phase."),
                note("lost", "It used the name Gone, but no output had it."),
                "The name Phase is gone. It stood for n.value.".into(),
            ],
            "{kind}"
        );
        assert!(graph.connections.is_empty());
        assert!(graph.nodes.iter().all(|n| !n.config.contains_key("time")));
        assert_eq!(graph.nodes.len(), 10);
    }
    let graph = open(json!({
        "nodes":[{"id":"n","kind":NUMBER},{"id":"p","kind":"pulse"}],
        "connections":[{"from":{"node":"n","port":"value"},"to":{"node":"p","port":"time"}}]
    }));
    assert_eq!(cables(&graph), ["n.value > p.time"]);
    assert!(graph.notes.is_empty());
}

#[test]
fn a_name_for_one_element_can_set_one_coordinate() {
    let graph = open(json!({
        "nodes":[
            {"id":"title","kind":"@gemma/motion#stagger","config":{"offset":0.25,"duration":0.5}},
            {"id":"camera","kind":"@gemma/scene#camera"}
        ],
        "globals":{"Third":{"node":"title","port":"progress.2"}},
        "bindings":{"title":{"elapsed":"Time"},"camera":{"eye.x":"Third"}}
    }));
    let wires = [
        "title.progress.2 > camera.eye.x",
        "clock.value > title.elapsed",
    ];
    assert_eq!(cables(&graph), wires);

    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut engine = project.engine(&graph).unwrap();
    let mut plan = engine.compile(&graph).unwrap();
    for (ms, x) in [(500, json!(0)), (875, json!(0.75)), (1000, json!(1))] {
        let values = plan.run_at(Duration::from_millis(ms)).unwrap();
        assert_eq!(values["camera"]["camera"]["eye"], json!([x, 4, 7]));
    }
}

#[test]
fn a_file_with_every_older_part_keeps_its_results() {
    let node = |id: &str, kind: &str, config: Value| json!({"id":id, "kind":format!("@gemma/{kind}"), "config":config});
    let wire = |from: &str, to: &str| {
        let end = |end: &str| {
            let (node, port) = end.split_once(' ').unwrap();
            json!({"node":node, "port":port})
        };
        json!({"from":end(from), "to":end(to)})
    };
    let mut graph = open(json!({
        "simulation_hz": 1000,
        "nodes":[
            node("half", "basics#number", json!({"value":0.5})),
            node("three", "basics#number", json!({"value":3})),
            node("beat", "signals#pulse", json!({"rate":2})),
            node("high", "signals#compare", json!({})),
            node("count", "signals#counter", json!({})),
            node("bar", "signals#beat-monitor", json!({"modulus":4})),
            node("phrase", "signals#beat-monitor", json!({"modulus":7})),
            node("loop", "signals#beat-monitor", json!({"modulus":2})),
            node("alarm", "signals#pulse-window", json!({"start":1, "width":500})),
            node("moved", "signals#pulse-window", json!({"width":200})),
            node("looped", "signals#pulse-window", json!({"start":0.5, "width":250})),
            node("stamp", "signals#sample", json!({})),
            node("first", "signals#coalesce", json!({})),
            node("live", "signals#time", json!({})),
            node("taken", "signals#capture-time", json!({})),
            node("later", "signals#delay", json!({"ms":40})),
            node("tint", "basics#color", json!({"model":"HSV", "color":[120, 100, 50]}))
        ],
        "connections":[
            wire("beat color.g", "high a"),
            wire("half value", "high b"),
            wire("count value", "bar count"),
            wire("bar step", "phrase count"),
            wire("loop step", "looped time"),
            wire("stamp value", "first value"),
            wire("live time", "later value")
        ],
        "globals":{
            "Bar":{"node":"bar","port":"step"},
            "Beat":{"node":"high","port":"value"},
            "Light":{"node":"beat","port":"color"},
            "Seconds":{"node":"live","port":"time"},
            "Three":{"node":"three","port":"value"}
        },
        "bindings":{
            "count":{"count":"Beat"}, "phrase":{"modulus":"Three"}, "loop":{"count":"Time"},
            "moved":{"start":"Three"}, "stamp":{"value":"Time","trigger":"Beat"},
            "first":{"fallback":"Bar"}, "taken":{"enabled":"Beat"}, "tint":{"model":"Seconds"}
        }
    }));
    let gone = |name: &str, rest: &str| format!("The name {name} is gone. {rest}");
    assert_eq!(
        std::mem::take(&mut graph.notes),
        [
            "looped now uses Time for the alarm preset. Its old clock override was removed. The cable came from loop.value.".into(),
            gone("Bar", "A cable from bar.value takes its place."),
            gone("Beat", "3 cables from high.value take its place."),
            gone("Light", "It stood for beat-rgb.value."),
            gone("Seconds", "It stood for live.value."),
            gone("Three", "2 cables from three.value take its place."),
            gone("Time", "3 cables from live.value take its place."),
        ]
    );
    let added: Vec<_> = graph.nodes[17..].iter().map(|n| n.id.as_str()).collect();
    assert_eq!(added, ["beat-rgb", "bar-modulus", "loop-modulus"]);
    assert_eq!(open(json!(graph)), graph);

    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let kinds: Vec<_> = graph.nodes.iter().map(|n| n.kind.as_str()).collect();
    assert_eq!(
        kinds,
        [
            NUMBER,
            NUMBER,
            "@gemma/motion#pulse",
            "@gemma/math#compare",
            "@gemma/signals#counter",
            "@gemma/math#math",
            "@gemma/math#math",
            "@gemma/math#math",
            "@gemma/motion#alarm",
            "@gemma/motion#alarm",
            "@gemma/motion#alarm",
            "@gemma/signals#sample",
            "@gemma/signals#switch",
            CLOCK,
            "@gemma/signals#sample",
            DELAY,
            "@gemma/graphics#color",
            "@gemma/basics#vector",
            NUMBER,
            NUMBER,
        ]
    );
    assert_eq!(graph.nodes[8].config["time"], 1);
    assert!(cables(&graph).contains(&"three.value > moved.time".to_owned()));
    let engine = project.engine(&graph).unwrap();
    let ids: Vec<_> = graph.nodes.iter().map(|n| n.id.clone()).collect();
    let mut live = engine.live(&graph).unwrap();
    for pressed in [true, false] {
        for alarm in &mut graph.nodes[8..11] {
            alarm.config.insert("startPressed".into(), pressed.into());
        }
        live.update(&graph).unwrap();
        live.refresh_at(&ids, Duration::ZERO).unwrap();
    }
    for (ms, expected) in [
        (
            1250,
            json!({"count":3, "bar":3, "phrase":0, "loop":1.25, "alarm":true, "moved":false,
                "looped":false, "stamp":1.126, "first":1.126, "taken":1.126, "live":1.25, "later":1.21}),
        ),
        (
            3100,
            json!({"count":6, "bar":2, "phrase":2, "loop":1.1, "alarm":false, "moved":true,
                "looped":false, "stamp":2.625, "first":2.625, "taken":2.625, "live":3.1, "later":3.06}),
        ),
    ] {
        live.refresh_at(&ids, Duration::from_millis(ms)).unwrap();
        let values = live.results();
        for (id, expected) in expected.as_object().unwrap() {
            assert_eq!(&values[id]["value"], expected, "{id} at {ms} ms");
        }
        assert_eq!(values["tint"]["color"], json!([0, 0.5, 0]));
    }
}
