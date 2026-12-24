mod common;
use common::library_node;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use std::time::Duration;

async fn library(names: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for name in names {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
}

fn feed(g: &mut Graph, node: &str, values: &[(&str, Value)]) {
    for (port, value) in values {
        let id = format!("{node}-{port}");
        g.nodes.push(
            serde_json::from_value(json!({"id":id,"kind":"fixed","config":{"value":value}}))
                .unwrap(),
        );
        g.connections.push(
            serde_json::from_value(
                json!({"from":{"node":id,"port":"value"},"to":{"node":node,"port":port}}),
            )
            .unwrap(),
        );
    }
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|&(a, out, b, input)| {
            json!({
                "from": {"node":a, "port":out}, "to": {"node":b, "port":input}
            })
        })
        .collect();
    serde_json::from_value(json!({"simulation_hz":1000,"nodes":nodes,"connections":wires})).unwrap()
}

#[tokio::test]
async fn boolean_is_an_output_only_latch() {
    let mut engine = library(&["boolean"]).await;
    let empty = Values::new();
    let spec = engine.resolve("boolean", &empty).unwrap();
    assert!(spec.inputs.is_empty());
    assert_eq!(
        engine.execute("boolean", &empty, &empty).unwrap()["value"],
        false
    );
    let on = Values::from([("value".into(), json!(true))]);
    assert_eq!(
        engine.execute("boolean", &on, &empty).unwrap()["value"],
        true
    );
}

#[tokio::test]
async fn unwired_locals_are_checked_and_wired_null_is_never_a_fallback() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "gain",
            r#"export default {
        inputs: {factor: input(number(), 2), mode: input(choice("x","y"), "x")},
        outputs: {result: number()},
        execute: ({inputs}) => ({result: inputs.factor})
    }"#,
        )
        .await
        .unwrap();
    assert_eq!(engine.config("gain").unwrap()["factor"], 2);
    let config = Values::from([("factor".into(), json!(7))]);
    for (values, expected) in [
        (Values::new(), json!(7)),
        (Values::from([("factor".into(), json!(11))]), json!(11)),
        (Values::from([("factor".into(), Value::Null)]), Value::Null),
    ] {
        assert_eq!(
            engine.execute("gain", &config, &values).unwrap()["result"],
            expected
        );
    }
    assert!(
        engine
            .resolve("gain", &Values::from([("mode".into(), json!("z"))]))
            .is_err()
    );
    engine
        .register("empty", "export default {outputs:{value:number()}}")
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"a","kind":"empty"},{"id":"b","kind":"gain","config":{"factor":7}}]),
        &[("a", "value", "b", "factor")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["b".to_string()];
    let frame = live.render(&ids).unwrap();
    assert!(frame.displays["b"]["driven"]["factor"].is_null());
    assert_eq!(
        frame.displays["b"]["widgets"][1]["widget"]["type"],
        "select"
    );
    live.refresh(&ids).unwrap();
    assert!(live.results()["b"]["result"].is_null());
    g.connections.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["b"]["result"], 7);
}

#[tokio::test]
async fn local_union_accepts_more_than_the_type_of_its_default() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "selector",
            r#"export default {
        inputs: { index: input(union(number(), boolean()), 0) },
        outputs: { value: number() },
        execute: ({inputs}) => ({value: Number(inputs.index)})
    }"#,
        )
        .await
        .unwrap();
    let config = Values::from([("index".into(), json!(true))]);
    assert_eq!(
        engine.execute("selector", &config, &Values::new()).unwrap()["value"],
        1
    );
}

#[tokio::test]
async fn component_wires_overlay_whole_color_and_disconnect_independently() {
    let mut engine = library(&["tint", "number"]).await;
    let mut g = graph(
        json!([
            {"id":"src","kind":"tint","config":{"color":[0.7,0.3,0.1]}},
            {"id":"out","kind":"tint","config":{"color":[0.2,0.4,0.6]}},
            {"id":"blue","kind":"number","config":{"value":0.9}}
        ]),
        &[
            ("src", "color.b", "out", "color.r"),
            ("blue", "value", "out", "color.b"),
            ("src", "color", "out", "color"),
        ],
    );
    let expected = json!([0.1, 0.3, 0.9]);
    let result = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(result["out"]["color"], expected);
    assert_eq!(result["out"]["color.r"], 0.1);
    let mut live = engine.live(&g).unwrap();
    let ids = ["out".to_string()];
    let frame = live.render(&ids).unwrap();
    assert_eq!(frame.displays["out"]["driven"]["color"], expected);
    assert_eq!(
        frame.displays["out"]["masked"]["color"],
        json!([true, false, true])
    );
    for color in [
        json!([0.1, 0.4, 0.9]),
        json!([0.1, 0.4, 0.6]),
        json!([0.2, 0.4, 0.6]),
    ] {
        g.connections.pop();
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["out"]["color"], color);
    }
}

#[tokio::test]
async fn switch_priority_skips_only_null_and_keeps_the_wired_index() {
    let mut engine = library(&["switch", "boolean", "fixed"]).await;
    for v in [
        json!(0),
        json!(false),
        json!(""),
        json!("last"),
        Value::Null,
    ] {
        let options = Values::from([("choices".into(), json!([null, null, null, null]))]);
        let inputs = Values::from([("case1".into(), Value::Null), ("case2".into(), v.clone())]);
        assert_eq!(
            engine.execute("switch", &options, &inputs).unwrap()["value"],
            v
        );
    }
    let mut g = graph(
        json!([
            {"id":"flag","kind":"boolean","config":{"value":true}},
            {"id":"s","kind":"switch","config":{"index":0}}
        ]),
        &[("flag", "value", "s", "index")],
    );
    feed(
        &mut g,
        "s",
        &[("case0", json!(false)), ("case1", json!(true))],
    );
    let read = |engine: &mut Engine, g: &Graph| {
        engine.compile(g).unwrap().run().unwrap()["s"]["value"].clone()
    };
    assert_eq!(read(&mut engine, &g), true);
    g.connections.remove(0);
    assert_eq!(read(&mut engine, &g), false);
    g.nodes[1].config.insert("index".into(), json!(1));
    assert_eq!(read(&mut engine, &g), true);
    g.nodes[1].config.insert("index".into(), Value::Null);
    assert_eq!(read(&mut engine, &g), false);
}

#[tokio::test]
async fn switch_rail_uses_socket_names_and_locks_even_on_a_null_cable() {
    let engine = library(&["switch", "sample", "clock", "fixed"]).await;
    let mut g = graph(
        json!([
            {"id":"t","kind":"sample"},{"id":"clock","kind":"clock"},
            {"id":"s","kind":"switch","config":{"index":"case2","choices":[null,null,null]},
             "input_groups":{"case":{"members":[1,2],"next":3}}}
        ]),
        &[
            ("t", "value", "s", "index"),
            ("clock", "value", "t", "value"),
        ],
    );
    feed(&mut g, "s", &[("case1", json!(20)), ("case2", json!(30))]);
    let ids = ["s".to_string()];
    let mut live = engine.live(&g).unwrap();
    live.refresh(&ids).unwrap();
    let slide = |live: &mut gemma::LiveGraph, y: f64| {
        live.ui_action("s", "slide", &json!({"gesture":"drag","y":y}))
            .unwrap()
    };
    assert!(live.results()["s"]["value"].is_null());
    assert!(slide(&mut live, 0.5).is_empty());
    g.connections.remove(0);
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["s"]["value"], 30);
    assert_eq!(slide(&mut live, 0.5)["index"], "case1");
    assert!(slide(&mut live, 1.0).is_empty());
    assert!(slide(&mut live, 0.0)["index"].is_null());
}

#[tokio::test]
async fn wired_switch_index_uses_visible_positions_after_removal() {
    let mut engine = library(&["switch", "boolean", "fixed"]).await;
    let mut g = graph(
        json!([
            {"id":"flag","kind":"boolean","config":{"value":true}},
            {"id":"s","kind":"switch","config":{"index":"case1","choices":[null,null,null]},
             "input_groups":{"case":{"members":[1,2],"next":3}}}
        ]),
        &[("flag", "value", "s", "index")],
    );
    feed(&mut g, "s", &[("case1", json!(20)), ("case2", json!(30))]);
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["s"]["value"], 30);
    g.connections.remove(0);
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["s"]["value"], 20);
    g.nodes[1].config.insert("index".into(), json!(1));
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["s"]["value"], 20);
}

#[test]
fn saved_switch_modes_become_optional_latches() {
    let g: Graph = serde_json::from_value(json!({"nodes":[
        {"id":"a","kind":"@gemma/signals#switch","config":{"mode":"First available","index":1}},
        {"id":"b","kind":"@gemma/signals#switch","config":{"mode":"Index","index":1}},
        {"id":"c","kind":"@gemma/signals#switch","config":{"mode":"Index"}}
    ]}))
    .unwrap();
    assert_eq!(g.nodes[0].config["index"], Value::Null);
    assert_eq!(g.nodes[1].config["index"], 1);
    assert_eq!(g.nodes[2].config["index"], 0);
    assert!(g.nodes.iter().all(|n| !n.config.contains_key("mode")));
}

#[tokio::test]
async fn saved_modulo_becomes_math_and_keeps_its_results() {
    let wire = |from: &str, port: &str, to: &str, input: &str| json!({"from":{"node":from,"port":port},"to":{"node":to,"port":input}});
    let mut g: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"n","kind":"@gemma/basics#number","config":{"value":-13}},
            {"id":"plain","kind":"@gemma/signals#beat-monitor"},
            {"id":"plain-modulus","kind":"@gemma/basics#number","config":{"value":5}},
            {"id":"set","kind":"@gemma/signals#beat-monitor","config":{"modulus":3}},
            {"id":"wired","kind":"@gemma/signals#beat-monitor","config":{"modulus":3}},
            {"id":"bound","kind":"@gemma/signals#beat-monitor","config":{"modulus":3}},
            {"id":"open","kind":"@gemma/signals#beat-monitor"},
            {"id":"lost","kind":"@gemma/signals#beat-monitor","config":{"modulus":3}}
        ],
        "connections":[
            wire("n", "value", "plain", "count"),
            wire("plain", "step", "set", "count"),
            wire("n", "value", "wired", "count"),
            wire("plain-modulus", "value", "wired", "modulus"),
            wire("n", "value", "lost", "count")
        ],
        "globals":{"Five":{"node":"plain-modulus","port":"value"},"Step":{"node":"plain","port":"step"}},
        "bindings":{"bound":{"count":"Step","modulus":"Five"},"set":{"modulus":null},"lost":{"modulus":"Nowhere"}}
    }))
    .unwrap();
    assert!(g.nodes.iter().all(|n| !n.kind.contains("beat-monitor")));
    let added: Vec<_> = g.nodes[8..]
        .iter()
        .map(|n| (n.id.as_str(), n.kind.as_str(), &n.config["value"]))
        .collect();
    let number = "@gemma/basics#number";
    assert_eq!(
        added,
        [
            ("plain-modulus_", number, &json!(8)),
            ("set-modulus", number, &json!(3)),
            ("open-modulus", number, &json!(8)),
            ("lost-modulus", number, &json!(3)),
        ]
    );
    assert_eq!(
        std::mem::take(&mut g.notes),
        [
            "lost.b used the name Nowhere, but no output had it.",
            "The name Five is gone. A cable from plain-modulus.value takes its place.",
            "The name Step is gone. A cable from plain.value takes its place.",
        ]
    );
    assert_eq!(serde_json::from_value::<Graph>(json!(g)).unwrap(), g);
    let mut engine = library(&["@gemma/math#math", number]).await;
    let mut plan = engine.compile(&g).unwrap();
    let values = plan.run().unwrap();
    for (id, expected) in [
        ("plain", json!(3)),
        ("set", json!(0)),
        ("wired", json!(2)),
        ("bound", json!(3)),
        ("open", Value::Null),
        ("lost", json!(2)),
    ] {
        assert_eq!(values[id]["value"], expected, "{id}");
    }
}

#[tokio::test]
async fn saved_coalesce_inputs_follow_their_rows_and_unplug_to_null() {
    let mut g: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"source","kind":"@gemma/signals#boolean"},
            {"id":"s","kind":"@gemma/signals#coalesce"},
            {"id":"t","kind":"@gemma/signals#coalesce"}
        ],
        "connections":[
            {"from":{"node":"source","port":"value"},"to":{"node":"s","port":"value"}},
            {"from":{"node":"s","port":"value"},"to":{"node":"t","port":"fallback"}}
        ],
        "bindings":{"s":{"fallback":"Time"},"t":{"value":null}},
        "globals":{"Result":{"node":"t","port":"value"}}
    }))
    .unwrap();
    assert_eq!(g.nodes[1].kind, "@gemma/signals#switch");
    assert_eq!(g.connections[0].to.port, "case0");
    assert_eq!(g.connections[1].to.port, "case1");
    assert_eq!(g.connections[2].from.to_string(), "clock.value");
    assert_eq!(g.connections[2].to.to_string(), "s.case1");
    assert_eq!(
        std::mem::take(&mut g.notes),
        [
            "The name Result is gone. It stood for t.value.",
            "The name Time is gone. A cable from clock.value takes its place."
        ]
    );
    assert_eq!(serde_json::from_value::<Graph>(json!(g)).unwrap(), g);
    let mut engine = library(&[
        "@gemma/signals#switch",
        "@gemma/basics#boolean",
        "@gemma/motion#clock",
    ])
    .await;
    let read = |engine: &mut Engine, g: &Graph| {
        engine
            .compile(g)
            .unwrap()
            .run_at(Duration::from_secs(2))
            .unwrap()["t"]["value"]
            .clone()
    };
    assert_eq!(read(&mut engine, &g), false);
    g.connections.remove(0);
    assert_eq!(read(&mut engine, &g).as_f64(), Some(2.));
    g.connections.clear();
    assert!(read(&mut engine, &g).is_null());
}

#[tokio::test]
async fn switch_handles_boolean_indexed_and_typed_wired_branches() {
    let mut engine = library(&[
        "switch", "boolean", "trig", "number", "color", "tint", "fixed",
    ])
    .await;
    let options = Values::from([("choices".into(), json!([null, null, null]))]);
    for (index, value) in [
        (json!(false), json!("ms")),
        (json!(true), json!("s")),
        (json!(1), json!("s")),
        (json!(2), json!("min")),
        (json!(3), Value::Null),
        (json!(0.5), Value::Null),
        (Value::Null, Value::Null),
    ] {
        let inputs = Values::from([
            ("index".into(), index),
            ("case0".into(), json!("ms")),
            ("case1".into(), json!("s")),
            ("case2".into(), json!("min")),
        ]);
        assert_eq!(
            engine.execute("switch", &options, &inputs).unwrap()["value"],
            value
        );
    }
    let mut g = graph(
        json!([
            {"id":"flag","kind":"boolean","config":{"value":true}},
            {"id":"units","kind":"switch"},
            {"id":"angle","kind":"number","config":{"value":90}}, {"id":"sin","kind":"trig"}
        ]),
        &[
            ("flag", "value", "units", "index"),
            ("units", "value", "sin", "unit"),
            ("angle", "value", "sin", "value"),
        ],
    );
    feed(
        &mut g,
        "units",
        &[("case0", json!("Radians")), ("case1", json!("Degrees"))],
    );
    assert_eq!(
        engine.compile(&g).unwrap().run().unwrap()["sin"]["value"],
        1
    );
    g.nodes[5].config.insert("value".into(), json!("invalid"));
    assert!(engine.check(&g).is_err());
    let g = graph(
        json!([
            {"id":"a","kind":"color","config":{"color":[1,0,0]}},
            {"id":"b","kind":"color","config":{"color":[0,1,0]}},
            {"id":"sw","kind":"switch","config":{"index":1}}, {"id":"c","kind":"tint"}
        ]),
        &[
            ("a", "color", "sw", "case0"),
            ("b", "color", "sw", "case1"),
            ("sw", "value", "c", "color"),
        ],
    );
    assert_eq!(
        engine.compile(&g).unwrap().run().unwrap()["c"]["color"],
        json!([0, 1, 0])
    );
}

#[tokio::test]
async fn pulses_end_after_their_width_and_previous_retains_the_last_distinct_input() {
    let engine = library(&[
        "boolean",
        "rising-edge",
        "falling-edge",
        "changed",
        "counter",
        "previous",
    ])
    .await;
    let mut g = graph(
        json!([
            {"id":"b","kind":"boolean"}, {"id":"r","kind":"rising-edge"},
            {"id":"f","kind":"falling-edge"}, {"id":"d","kind":"changed"},
            {"id":"c","kind":"counter"}, {"id":"p","kind":"previous"}
        ]),
        &[
            ("b", "value", "r", "value"),
            ("b", "value", "f", "value"),
            ("b", "value", "d", "value"),
            ("r", "value", "c", "count"),
            ("b", "value", "p", "value"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["r", "f", "d", "c", "p"].map(str::to_owned);
    assert!(live.refresh_at(&ids, Duration::ZERO).unwrap());
    assert!(live.results()["p"]["value"].is_null());
    assert_eq!(live.results()["d"]["value"], false);
    for (i, (b, count)) in [(true, 1), (false, 1), (true, 2)].into_iter().enumerate() {
        let now = Duration::from_millis(1 + i as u64 * 101);
        g.nodes[0].config.insert("value".into(), json!(b));
        live.update(&g).unwrap();
        live.displays(&ids).unwrap();
        assert!(live.refresh_at(&ids, now).unwrap());
        assert!(
            live.refresh_at(&ids, now + Duration::from_millis(99))
                .unwrap()
        );
        let r = live.results();
        assert_eq!(r["c"]["value"], count);
        assert_eq!(r["p"]["value"], !b);
        assert_eq!(r["r"]["value"], b);
        assert_eq!(r["f"]["value"], !b);
        assert_eq!(r["d"]["value"], true);
        assert!(
            live.refresh_at(&ids, now + Duration::from_millis(100))
                .unwrap()
        );
        assert_eq!(live.results()["p"]["value"], !b);
        for id in ["r", "f", "d"] {
            assert_eq!(live.results()[id]["value"], false);
        }
    }
}

#[tokio::test]
async fn retained_samples_support_changing_vector_lengths_and_independent_instances() {
    let mut engine = library(&["hold", "previous", "changed"]).await;
    engine
        .register(
            "seq",
            r#"export default {
        outputs:{v:vector(), sample:boolean()},
        execute() {
            const now = performance.now();
            return {v:Array(now+1).fill(now),sample:now===0};
        }
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([
            {"id":"s","kind":"seq"},{"id":"p","kind":"previous"},{"id":"h","kind":"hold"},
            {"id":"off","kind":"hold"},{"id":"diff","kind":"changed"}
        ]),
        &[
            ("s", "v", "p", "value"),
            ("s", "v", "h", "value"),
            ("s", "v", "off", "value"),
            ("s", "sample", "h", "enabled"),
            ("h", "value", "diff", "value"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(
        plan.interfaces()["h"].outputs["value"],
        plan.interfaces()["s"].outputs["v"]
    );
    for i in 0..4 {
        let r = plan.run().unwrap();
        assert_eq!(r["h"]["value"], json!([0]));
        assert!(r["off"]["value"].is_null());
        assert_eq!(r["diff"]["value"], false);
        if i > 0 {
            assert_eq!(r["p"]["value"], json!(vec![i - 1; i]));
        }
    }
}

#[tokio::test]
async fn switching_to_a_matching_string_emits_one_pulse() {
    let engine = library(&["switch", "equals", "rising-edge", "fixed"]).await;
    let mut g = graph(
        json!([
            {"id":"units","kind":"switch","config":{"choices":[null,null,null]}},
            {"id":"minutes","kind":"equals"},
            {"id":"enter","kind":"rising-edge"}
        ]),
        &[
            ("units", "value", "minutes", "a"),
            ("minutes", "value", "enter", "value"),
        ],
    );
    let units = ["ms", "s", "min"].map(|v| json!(v));
    feed(
        &mut g,
        "units",
        &[
            ("case0", units[0].clone()),
            ("case1", units[1].clone()),
            ("case2", units[2].clone()),
        ],
    );
    feed(&mut g, "minutes", &[("b", json!("min"))]);
    let mut live = engine.live(&g).unwrap();
    let ids = ["units", "enter"].map(str::to_owned);
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    assert_eq!(live.results()["enter"]["value"], false);
    g.nodes[0].config.insert("index".into(), json!(2));
    live.update(&g).unwrap();
    live.refresh_at(&ids, Duration::from_millis(50)).unwrap();
    assert_eq!(live.results()["enter"]["value"], true);
    assert_eq!(live.results()["units"]["value"], "min");
    live.refresh_at(&ids, Duration::from_millis(200)).unwrap();
    assert_eq!(live.results()["enter"]["value"], false);
    assert_eq!(live.results()["units"]["value"], "min");
}

#[tokio::test]
async fn counter_reset_input_takes_priority_over_a_count_edge() {
    let engine = library(&["boolean", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"a","kind":"boolean"}, {"id":"b","kind":"boolean"}, {"id":"c","kind":"counter"}
        ]),
        &[("a", "value", "c", "count"), ("b", "value", "c", "reset")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["c".to_string()];
    for (tick, (count, reset, expected)) in [
        (false, false, 0),
        (true, false, 1),
        (false, false, 1),
        (true, true, 0),
        (true, false, 0),
        (false, false, 0),
        (true, false, 1),
    ]
    .into_iter()
    .enumerate()
    {
        g.nodes[0].config.insert("value".into(), json!(count));
        g.nodes[1].config.insert("value".into(), json!(reset));
        live.update(&g).unwrap();
        live.refresh_at(&ids, Duration::from_millis(tick as u64))
            .unwrap();
        assert_eq!(live.results()["c"]["value"], expected);
    }
}

#[tokio::test]
async fn button_holds_its_level_and_each_press_is_counted_and_timestamped_once() {
    let engine = library(&["button", "counter", "sample", "clock"]).await;
    let mut g = graph(
        json!([
            {"id":"b","kind":"button"},{"id":"c","kind":"counter"},{"id":"t","kind":"sample"},
            {"id":"clock","kind":"clock"}
        ]),
        &[
            ("b", "value", "c", "count"),
            ("b", "value", "t", "trigger"),
            ("clock", "value", "t", "value"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["b", "c", "t"].map(str::to_owned);
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    assert!(live.results()["t"]["value"].is_null());
    for n in 1..=2 {
        let start = Duration::from_secs(n);
        while !live.advance_before(start, 100).unwrap().reached {}
        g.nodes[0].config.insert("pressed".into(), json!(true));
        live.update(&g).unwrap();
        let end = start + Duration::from_millis(250);
        live.refresh_at(&ids, end).unwrap();
        assert_eq!(live.results()["b"]["value"], true);
        assert_eq!(live.results()["t"]["value"], n);
        g.nodes[0].config.insert("pressed".into(), json!(false));
        live.update(&g).unwrap();
        live.refresh_at(&ids, end).unwrap();
        assert_eq!(live.results()["b"]["value"], false);
        assert_eq!(live.results()["t"]["value"], n);
        assert_eq!(live.results()["c"]["value"], n);
    }
}

#[tokio::test]
async fn pressing_enable_after_unplugging_value_captures_null() {
    let engine = library(&["boolean", "button", "hold"]).await;
    let mut g = graph(
        json!([
            {"id":"source","kind":"boolean","config":{"value":true}},
            {"id":"button","kind":"button","config":{"pressed":true}},
            {"id":"h","kind":"hold"}
        ]),
        &[
            ("button", "value", "h", "enabled"),
            ("source", "value", "h", "value"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["h".into()];
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["h"]["value"], true);

    g.connections.pop();
    for (pressed, expected) in [
        (true, json!(true)),
        (false, json!(true)),
        (true, Value::Null),
        (false, Value::Null),
    ] {
        g.nodes[1].config.insert("pressed".into(), json!(pressed));
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        assert_eq!(live.results()["h"]["value"], expected);
    }
}

#[tokio::test]
async fn hold_keeps_its_sample_when_either_cable_is_removed() {
    for first in [0, 1] {
        let engine = library(&["number", "boolean", "hold"]).await;
        let mut g = graph(
            json!([
                {"id":"n","kind":"number","config":{"value":42}},
                {"id":"gate","kind":"boolean","config":{"value":true}},
                {"id":"h","kind":"hold"}
            ]),
            &[
                ("n", "value", "h", "value"),
                ("gate", "value", "h", "enabled"),
            ],
        );
        let ids = ["h".into()];
        let mut live = engine.live(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 42);
        let value = g.connections[0].clone();
        for index in [first, 0] {
            let removed = g.connections.remove(index);
            live.update(&g).unwrap();
            live.refresh(&ids).unwrap();
            assert!(live.errors().is_empty());
            assert_eq!(live.results()["h"]["value"], 42, "removed {:?}", removed.to);
        }
        g.nodes[0].config.insert("value".into(), json!(17));
        g.connections.push(value);
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 42);
        g.nodes[2].config.insert("enabled".into(), json!(true));
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 17);

        g.nodes[2].config.insert("enabled".into(), json!(false));
        let mut cable = g.connections.pop().unwrap();
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 17);
        cable.from.node = "gate".into();
        g.connections.push(cable);
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        assert!(live.results()["h"]["value"].is_null());
    }
}

#[tokio::test]
async fn sample_takes_the_value_at_a_rise_and_hold_tracks_the_whole_high_level() {
    let mut engine = library(&["sample", "hold"]).await;
    engine
        .register(
            "feed",
            r#"export default {
        config:{i:0}, outputs:{v:any(), gate:boolean()},
        execute:({config:{i}})=>({
            v:["first",0,false,false,7,[2,3],0,0,null,null][i],
            gate:[true,true,false,true,null,true,false,true,false,true][i]
        })
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"f","kind":"feed"},{"id":"s","kind":"sample"},{"id":"h","kind":"hold"}]),
        &[
            ("f", "gate", "s", "trigger"),
            ("f", "gate", "h", "enabled"),
            ("f", "v", "s", "value"),
            ("f", "v", "h", "value"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["s".into(), "h".into()];
    let sampled = json!([
        "first",
        "first",
        "first",
        false,
        false,
        [2, 3],
        [2, 3],
        0,
        0,
        null
    ]);
    let tracked = json!(["first", 0, 0, false, false, [2, 3], [2, 3], 0, 0, null]);
    for i in 0..10 {
        g.nodes[0].config.insert("i".into(), json!(i));
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        assert_eq!(live.results()["s"]["value"], sampled[i], "sample {i}");
        assert_eq!(live.results()["h"]["value"], tracked[i], "hold {i}");
    }
}

#[tokio::test]
async fn failed_compiled_step_does_not_consume_a_previous_sample_or_count_twice() {
    let mut engine = library(&["counter", "previous"]).await;
    engine
        .register(
            "source",
            r#"export default {
        outputs:{high:boolean(), n:number()},
        execute:()=>({high:performance.now()!==1,n:performance.now()})
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"let failOnce = true;
    export default {
        inputs:{value:number(), previous:number()},
        execute() {
            if (performance.now()===1 && failOnce) { failOnce=false; throw Error("retry"); }
            return {};
        }
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([
            {"id":"s","kind":"source"},{"id":"c","kind":"counter"},
            {"id":"p","kind":"previous"},{"id":"end","kind":"sink"}
        ]),
        &[
            ("s", "high", "c", "count"),
            ("s", "n", "p", "value"),
            ("c", "value", "end", "value"),
            ("p", "value", "end", "previous"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["c"]["value"], 1);
    assert!(plan.run().is_err());
    let r = plan.run().unwrap();
    assert_eq!(r["s"]["n"], 1);
    assert_eq!(r["p"]["value"], 0);
    assert_eq!(r["c"]["value"], 1);
    assert_eq!(plan.run().unwrap()["c"]["value"], 2);
}

#[tokio::test]
async fn color_opacity_slider_reaches_both_stops_and_locks_when_disabled() {
    let engine = library(&["color"]).await;
    let g = graph(
        json!([
            {"id":"off","kind":"color","config":{"opacity":0.6}},
            {"id":"on","kind":"color","config":{"alpha":true,"opacity":0.6}}
        ]),
        &[],
    );
    let mut live = engine.live(&g).unwrap();
    live.refresh(&["off".into(), "on".into()]).unwrap();
    let mut slide = |id, x: f64| {
        live.ui_action(id, "slideOpacity", &json!({"gesture":"drag","x":x}))
            .unwrap()
    };
    for x in [0., 0.5, 1.] {
        assert!(slide("off", x).is_empty());
        assert_eq!(slide("on", x)["opacity"], x);
    }
}

#[tokio::test]
async fn color_has_one_output_and_preserves_opacity_while_disabled() {
    let mut engine = library(&["color"]).await;
    let mut g = graph(
        json!([{"id":"c","kind":"color","config":{"color":[0,1,0],"opacity":0.25}}]),
        &[],
    );
    for alpha in [false, true, false, true] {
        g.nodes[0].config.insert("alpha".into(), json!(alpha));
        let mut plan = engine.compile(&g).unwrap();
        let spec = &plan.interfaces()["c"];
        assert!(spec.inputs.is_empty());
        assert_eq!(spec.outputs.len(), 1);
        let expected = if alpha {
            json!([0, 1, 0, 0.25])
        } else {
            json!([0, 1, 0])
        };
        assert_eq!(plan.run().unwrap()["c"]["color"], expected);
    }
}

#[tokio::test]
async fn numbers_drive_mix_weights_and_mixed_color_channels_feed_other_nodes() {
    let mut engine = library(&["number", "mix", "color", "compare", "logic"]).await;
    let mut g = graph(
        json!([
            {"id":"w","kind":"number","config":{"value":3}},
            {"id":"t","kind":"number","config":{"value":0.5}},
            {"id":"a","kind":"color","config":{"color":[1,0,0]}},
            {"id":"b","kind":"color","config":{"color":[0,0,1]}},
            {"id":"m","kind":"mix","config":{"weights":{"in0":1}}},
            {"id":"gt","kind":"compare"},{"id":"invert","kind":"logic","config":{"op":"NOT"}}
        ]),
        &[
            ("a", "color", "m", "in0"),
            ("b", "color", "m", "in1"),
            ("m", "mean.r", "gt", "a"),
            ("t", "value", "gt", "b"),
            ("gt", "value", "invert", "a"),
            ("w", "value", "m", "weights.in0"),
        ],
    );
    let result = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(result["m"]["mean"], json!([0.75, 0, 0.25]));
    assert_eq!(result["invert"]["value"], false);
    g.connections.pop();
    let result = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(result["m"]["mean"], json!([0.5, 0, 0.5]));
    assert_eq!(result["invert"]["value"], true);
}

#[tokio::test]
async fn null_overrides_do_not_become_zero_or_restore_the_local_value() {
    let mut engine = library(&["tint", "switch", "mix", "trig"]).await;
    let blank = Values::new();
    for (kind, inputs, output) in [
        ("tint", json!({"color.r":null}), "color"),
        ("switch", json!({"index":false,"case0":null}), "value"),
        ("mix", json!({"in0":[1,0,0],"weights.in0":null}), "mean"),
        ("trig", json!({"value":90,"unit":null}), "value"),
        ("trig", json!({"value":90,"function":null}), "value"),
    ] {
        let inputs = serde_json::from_value(inputs).unwrap();
        assert_eq!(
            engine.execute(kind, &blank, &inputs).unwrap()[output],
            Value::Null,
            "{kind}"
        );
    }
}
