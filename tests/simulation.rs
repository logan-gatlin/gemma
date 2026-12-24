mod common;
use common::library_node;
use gemma::{Engine, Error, Graph, GraphError, Shape};
use serde_json::{Value, json};

async fn library(kinds: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for kind in kinds {
        let source = if *kind == "test-window" {
            r#"export default {
                config:{start:0, width:1}, outputs:{value:boolean()},
                execute({config:{start,width}}) {
                    const now = performance.now();
                    return {value:now >= start * 1000 && now < start * 1000 + width};
                }
            }"#
            .to_owned()
        } else {
            library_node(kind)
        };
        engine.register(kind, source).await.unwrap();
    }
    engine
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let connections: Vec<_> = wires
        .iter()
        .map(|(a, out, b, input)| {
            json!({
                "from":{"node":a,"port":out}, "to":{"node":b,"port":input}
            })
        })
        .collect();
    serde_json::from_value(json!({"simulation_hz":1000,"nodes":nodes,"connections":connections}))
        .unwrap()
}

#[test]
fn legacy_capture_wires_and_globals_follow_the_held_output_only() {
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"now","kind":"@gemma/signals#time"},
            {"id":"last","kind":"@gemma/signals#capture-time","config":{"clock":7}},
            {"id":"other","kind":"@gemma/signals#time"}
        ],
        "bindings":{"last":{"clock":null,"enabled":"Beat"}},
        "connections":[
            {"from":{"node":"now","port":"time"},"to":{"node":"last","port":"clock"}},
            {"from":{"node":"last","port":"time"},"to":{"node":"other","port":"time"}}
        ],
        "globals":{"Stamp":{"node":"last","port":"time"}}
    }))
    .unwrap();
    assert_eq!(graph.nodes[0].kind, "@gemma/motion#clock");
    assert_eq!(graph.nodes[1].kind, "@gemma/signals#sample");
    assert_eq!(graph.nodes[3].kind, "@gemma/signals#delay");
    assert_eq!(graph.nodes[3].config["ms"], 0);
    assert_eq!(graph.connections[0].from.port, "value");
    assert_eq!(graph.connections[0].to.node, "last-clock");
    assert_eq!(graph.connections[1].from.node, "last");
    assert_eq!(graph.connections[1].from.port, "value");
    assert_eq!(graph.connections[2].from.node, "last-clock");
    assert_eq!(graph.connections[2].to.node, "last");
    assert_eq!(
        std::mem::take(&mut graph.notes),
        [
            "last.trigger used the name Beat, but no output had it.",
            "The name Stamp is gone. It stood for last.value."
        ]
    );
    let saved = serde_json::to_value(&graph).unwrap();
    assert_eq!(serde_json::from_value::<Graph>(saved).unwrap(), graph);
}

#[tokio::test]
async fn feedback_requires_a_finite_shape_and_checks_the_return_connection() {
    let mut engine = library(&["delay", "repeat", "switch", "fixed"]).await;
    engine
        .register(
            "wrap",
            r#"export default {
        inputs: {x:any()}, outputs:({shapes})=>({y:array(shapes.x)})
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "format",
            r#"export default {
        inputs: {x:number()}, outputs:{y:string()}
    }"#,
        )
        .await
        .unwrap();
    for (kind, recursive) in [("wrap", true), ("format", false)] {
        let mut g = graph(
            json!([{"id":"a","kind":kind},{"id":"b","kind":"delay"}]),
            &[("a", "y", "b", "value"), ("b", "value", "a", "x")],
        );
        for _ in 0..2 {
            match engine.check(&g) {
                Err(Error::Graph(GraphError::FeedbackType(_))) if recursive => (),
                Err(Error::Graph(GraphError::Mismatch { .. })) if !recursive => (),
                result => panic!("{result:?}"),
            }
            g.nodes.reverse();
        }
    }
    let growing = graph(
        json!([{"id":"repeat","kind":"repeat"},{"id":"d","kind":"delay"}]),
        &[
            ("repeat", "repeated", "d", "value"),
            ("d", "value", "repeat", "samples"),
        ],
    );
    assert_eq!(
        serde_json::to_value(&engine.check(&growing).unwrap()["repeat"].outputs["repeated"])
            .unwrap(),
        json!({"length":"*","items":"number"})
    );
    let choice = graph(
        json!([
            {"id":"a","kind":"switch","config":{"choices":[null,null,null]}},{"id":"d","kind":"delay"},
            {"id":"x","kind":"fixed"},{"id":"y","kind":"fixed","config":{"value":true}}
        ]),
        &[
            ("x", "value", "a", "case0"),
            ("y", "value", "a", "case1"),
            ("a", "value", "d", "value"),
            ("d", "value", "a", "case2"),
        ],
    );
    assert!(matches!(
        engine.check(&choice).unwrap()["a"].outputs["value"],
        Shape::Union { .. }
    ));
}

use std::time::Duration;
fn ms(t: u64) -> Duration {
    Duration::from_millis(t)
}

#[tokio::test]
async fn feedback_reads_the_previous_tick_and_executes_once_in_either_node_order() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "increment",
            r#"export default {
        stateful:true, inputs:{x:input(number(),42)}, outputs:{y:number(),calls:number()},
        execute({inputs,previous}) {
            return {y:(inputs.x ?? 0) + 1, calls:(previous?.outputs.calls ?? 0) + 1};
        }
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"n","kind":"increment"},{"id":"d","kind":"delay","config":{"ms":0.01}}]),
        &[("n", "y", "d", "value"), ("d", "value", "n", "x")],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        for i in [0, 1, 1, 100, 0, 7] {
            let r = plan.run_at(ms(i)).unwrap();
            assert_eq!(r["n"]["y"], i + 1);
            assert_eq!(r["n"]["calls"], i + 1);
            assert_eq!(r["d"]["value"], if i == 0 { Value::Null } else { json!(i) });
        }
        drop(plan);
        g.nodes.reverse();
    }
}

#[tokio::test]
async fn each_feedback_path_needs_its_own_fixed_positive_delay() {
    let mut engine = library(&["delay", "number", "relay"]).await;
    engine
        .register(
            "add",
            r#"export default {
        inputs:{x:number(), other:number()}, outputs:{y:number()},
        execute:({inputs:{x,other}})=>({y:(x??0)+(other??0)+1})
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"n","kind":"add"},{"id":"d","kind":"delay","config":{"ms":0}},
               {"id":"width","kind":"number","config":{"value":1}}]),
        &[("n", "y", "d", "value"), ("d", "value", "n", "x")],
    );
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::InstantFeedback(_)))
    ));
    g.nodes[1].config.insert("ms".into(), json!(1));
    engine.check(&g).unwrap();
    for (a, output, b, input) in [("width", "value", "d", "ms"), ("n", "y", "n", "other")] {
        g.connections.push(
            serde_json::from_value(json!({
                "from":{"node":a,"port":output},"to":{"node":b,"port":input}
            }))
            .unwrap(),
        );
        assert!(matches!(
            engine.check(&g),
            Err(Error::Graph(GraphError::InstantFeedback(_)))
        ));
        g.connections.pop();
    }
}

#[tokio::test]
async fn simultaneous_transitions_never_leak_glitches_to_other_nodes() {
    let mut engine = library(&["logic"]).await;
    engine
        .register(
            "edge",
            r#"export default {
        config:{high:true}, stateful:true, outputs:{v:boolean()},
        execute({tick,config}) {
            return {v:tick===0 ? config.high : !config.high}
        }
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "trap",
            r#"export default {
        inputs:{value:boolean()}, outputs:{ok:boolean()},
        execute({inputs}){if(inputs.value) throw Error("AND glitched");return {ok:true}}
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"a","kind":"edge"},{"id":"b","kind":"edge","config":{"high":false}},
        {"id":"and","kind":"logic"},{"id":"sink","kind":"trap"}]),
        &[
            ("a", "v", "and", "a"),
            ("b", "v", "and", "b"),
            ("and", "value", "sink", "value"),
        ],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        let r = plan.run_at(ms(5)).unwrap();
        assert_eq!(r["a"]["v"], false);
        assert_eq!(r["b"]["v"], true);
        assert_eq!(r["sink"]["ok"], true);
        drop(plan);
        g.nodes.reverse();
    }
}

#[tokio::test]
async fn delay_processes_every_sample_at_2khz_even_for_slow_consumers() {
    let kinds = [
        "delay",
        "counter",
        "sample",
        "test-window",
        "logic",
        "clock",
    ];
    let mut engine = library(&kinds).await;
    let mut g = graph(
        json!([
            {"id":"a","kind":"test-window","config":{"start":0.001,"width":1}},
            {"id":"b","kind":"test-window","config":{"start":0.0015,"width":1}},
            {"id":"and","kind":"logic"}, {"id":"wait","kind":"delay","config":{"ms":10}},
            {"id":"c","kind":"counter"},{"id":"time","kind":"sample"},
            {"id":"clock","kind":"clock"}
        ]),
        &[
            ("a", "value", "and", "a"),
            ("b", "value", "and", "b"),
            ("and", "value", "wait", "value"),
            ("wait", "value", "c", "count"),
            ("wait", "value", "time", "trigger"),
            ("clock", "value", "time", "value"),
        ],
    );
    g.simulation_hz = 2_000;
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run_at(ms(9)).unwrap()["wait"]["value"], Value::Null);
    assert_eq!(plan.run_at(ms(10)).unwrap()["wait"]["value"], false);
    assert_eq!(
        plan.run_at(Duration::from_micros(11500)).unwrap()["wait"]["value"],
        true
    );
    let observed = plan.run_at(ms(12)).unwrap();
    assert_eq!(observed["wait"]["value"], false);
    assert_eq!(observed["c"]["value"], 1);
    assert_eq!(observed["time"]["value"], 0.0115);
    drop(plan);
    let slow = engine.compile(&g).unwrap().run_at(ms(12)).unwrap();
    assert_eq!(slow, observed);
    let mut live = engine.live(&g).unwrap();
    let mut steps = 0;
    loop {
        let p = live.advance_to(ms(12), 1).unwrap();
        steps += p.steps;
        if p.reached {
            break;
        }
        assert_eq!(p.steps, 1);
    }
    assert_eq!(steps, 25);
    live.refresh_at(&["c".into(), "time".into()], ms(12))
        .unwrap();
    assert_eq!(live.results()["time"]["value"], 0.0115);
    assert_eq!(live.results()["c"]["value"], 1);
}

#[tokio::test]
async fn advancing_and_rewinding_a_timed_feedback_loop_preserves_every_update() {
    let mut engine = library(&["delay", "switch", "number", "relay"]).await;
    engine.register("plus",r#"export default {
       inputs:{n:number()},outputs:{v:number()},execute:({inputs})=>({v:inputs.n===null?null:inputs.n+1})
    }"#).await.unwrap();
    let mut g = graph(
        json!([
            {"id":"seed","kind":"number","config":{"value":10}},
            {"id":"initial","kind":"switch","config":{"choices":[null,null]}},
            {"id":"plus","kind":"plus"},
            {"id":"delay","kind":"delay","config":{"ms":10}}
        ]),
        &[
            ("seed", "value", "initial", "case1"),
            ("delay", "value", "initial", "case0"),
            ("initial", "value", "plus", "n"),
            ("plus", "v", "delay", "value"),
        ],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        let start = plan.run_at(ms(0)).unwrap();
        assert_eq!(start["initial"]["value"], 10);
        assert_eq!(start["delay"]["value"], Value::Null);
        assert_eq!(plan.run_at(ms(999)).unwrap()["delay"]["value"], 109);
        assert_eq!(plan.run_at(ms(1000)).unwrap()["delay"]["value"], 110);
        assert_eq!(plan.run_at(ms(500)).unwrap()["delay"]["value"], 60);
        assert_eq!(plan.run_at(ms(1000)).unwrap()["delay"]["value"], 110);
        drop(plan);
        g.nodes.reverse();
    }
    let mut live = engine.live(&g).unwrap();
    let mut progress = live.advance_to(ms(1000), 3).unwrap();
    assert!(progress.time < 1.);
    assert!(!progress.reached);
    assert_eq!(progress.queued, 1);
    while !progress.reached {
        progress = live.advance_to(ms(1000), 3).unwrap();
    }
    live.refresh_at(&["delay".into()], ms(1000)).unwrap();
    assert_eq!(live.results()["delay"]["value"], 110);
    live.reset().unwrap();
    live.refresh_at(&["delay".into()], ms(10)).unwrap();
    assert_eq!(live.results()["delay"]["value"], 11);
}

#[tokio::test]
async fn alarm_latches_each_preset_and_loops_only_while_start_is_high() {
    let engine = library(&["alarm", "boolean", "number"]).await;
    let mut g = graph(
        json!([
            {"id":"timer","kind":"alarm","config":{"width":2}},
            {"id":"go","kind":"boolean"},
            {"id":"stop","kind":"boolean"},
            {"id":"setting","kind":"number","config":{"value":0.005}}
        ]),
        &[
            ("go", "value", "timer", "start"),
            ("stop", "value", "timer", "reset"),
            ("setting", "value", "timer", "time"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["timer".into()];
    let mut check = |at, g: &Graph, seconds: Option<f64>, high| {
        live.update(g).unwrap();
        live.refresh_at(&ids, ms(at)).unwrap();
        let sample = &live.results()["timer"];
        assert_eq!(sample["remaining"], json!(seconds), "at {at}ms");
        assert_eq!(sample["value"], json!(high), "at {at}ms");
    };
    check(20, &g, None, false);
    g.nodes[1].config.insert("value".into(), true.into());
    check(21, &g, Some(0.005), false);
    g.nodes[3].config.insert("value".into(), json!(0.003));
    check(25, &g, Some(0.001), false);
    check(26, &g, Some(0.003), true);
    check(27, &g, Some(0.002), true);
    check(28, &g, Some(0.001), false);
    check(29, &g, Some(0.003), true);
    g.nodes[1].config.insert("value".into(), false.into());
    check(32, &g, None, true);
    check(34, &g, None, false);
    check(40, &g, None, false);

    g.nodes[0].config.insert("startPressed".into(), true.into());
    check(41, &g, Some(0.003), false);
    g.nodes[0]
        .config
        .insert("startPressed".into(), false.into());
    check(44, &g, None, true);
    g.nodes[0].config.insert("resetPressed".into(), true.into());
    check(45, &g, None, false);
    g.nodes[0]
        .config
        .insert("resetPressed".into(), false.into());
    g.nodes[1].config.insert("value".into(), true.into());
    check(46, &g, Some(0.003), false);
    g.nodes[2].config.insert("value".into(), true.into());
    check(47, &g, None, false);
    check(50, &g, None, false);
    g.nodes[2].config.insert("value".into(), false.into());
    check(51, &g, Some(0.003), false);
}

#[tokio::test]
async fn alarm_uses_whole_ticks_and_rings_across_overlapping_cycles() {
    let mut engine = library(&["alarm"]).await;
    let mut g = graph(
        json!([
            {"id":"fast","kind":"alarm","config":{"time":0.001,"width":0.1,"startPressed":true}},
            {"id":"zero","kind":"alarm","config":{"time":0,"startPressed":true}},
            {"id":"overlap","kind":"alarm","config":{"time":0.02,"width":35,"startPressed":true}},
            {"id":"exact","kind":"alarm","config":{"time":2.007,"width":1,"startPressed":true}}
        ]),
        &[],
    );
    g.simulation_hz = 100;
    let mut plan = engine.compile(&g).unwrap();
    for at in [0, 9, 10, 11, 20, 39, 40, 55, 1000, 0] {
        let results = plan.run_at(ms(at)).unwrap();
        assert_eq!(results["fast"]["value"], at >= 10);
        assert_eq!(results["zero"]["value"], true);
        assert_eq!(results["overlap"]["value"], at >= 20);
    }
    drop(plan);
    g.simulation_hz = 1000;
    let mut plan = engine.compile(&g).unwrap();
    for at in [2006, 2007, 2008, 4013, 4014, 4015] {
        assert_eq!(
            plan.run_at(ms(at)).unwrap()["exact"]["value"],
            at % 2007 == 0
        );
    }
}

#[tokio::test]
async fn an_edge_pulse_restarts_instead_of_flickering() {
    let engine = library(&["test-window", "changed", "counter"]).await;
    let g = graph(
        json!([
            {"id":"window","kind":"test-window","config":{"start":0.05,"width":30}},
            {"id":"pulse","kind":"changed","config":{"width":100}},
            {"id":"count","kind":"counter"}
        ]),
        &[
            ("window", "value", "pulse", "value"),
            ("pulse", "value", "count", "count"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["window", "pulse", "count"].map(str::to_string);
    for (time, value) in [
        (49, false),
        (50, true),
        (80, true),
        (179, true),
        (180, false),
    ] {
        live.refresh_at(&ids, ms(time)).unwrap();
        assert_eq!(live.results()["pulse"]["value"], value, "at {time}ms");
    }
    assert_eq!(live.results()["count"]["value"], 1);
}

#[tokio::test]
async fn a_large_chain_runs_with_a_flat_stack() {
    use gemma::{Connection, Endpoint, Node};
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "pass",
            r#"export default {
       inputs:{v:number()}, outputs:{v:number()}, execute:({inputs})=>({v:(inputs.v ?? 0)+1})
    }"#,
        )
        .await
        .unwrap();
    let mut g = Graph::default();
    let port = |i: usize| Endpoint {
        node: i.to_string(),
        port: "v".into(),
    };
    let count = 10_000;
    for i in (0..count).rev() {
        g.nodes.push(Node {
            id: i.to_string(),
            kind: "pass".into(),
            config: Default::default(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        if i > 0 {
            g.connections.push(Connection {
                from: port(i - 1),
                to: port(i),
            });
        }
    }
    let mut live = engine.live(&g).unwrap();
    let last = (count - 1).to_string();
    assert_eq!(live.advance_to(ms(0), 1).unwrap().steps, 1);
    live.refresh_at(std::slice::from_ref(&last), ms(0)).unwrap();
    assert_eq!(live.results()[&last]["v"], count);
}

#[tokio::test]
async fn external_input_and_delay_delivery_are_read_on_the_same_tick() {
    let engine = library(&["boolean", "delay", "logic", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"before","kind":"boolean","config":{"value":true}},
            {"id":"after","kind":"boolean","config":{"value":true}},
            {"id":"delayed","kind":"delay","config":{"ms":10}},
            {"id":"and","kind":"logic"},
            {"id":"counter","kind":"counter"}
        ]),
        &[
            ("before", "value", "and", "a"),
            ("after", "value", "delayed", "value"),
            ("delayed", "value", "and", "b"),
            ("and", "value", "counter", "count"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let p = live.advance_before(ms(10), 10).unwrap();
    assert!(p.reached);
    assert_eq!(p.steps, 10);
    assert_eq!(p.time, 0.009);
    assert_eq!(p.next, Some(0.01));
    assert_eq!(p.queued, 1);
    g.nodes[0].config.insert("value".into(), json!(false));
    live.update(&g).unwrap();
    let p = live.advance_to(ms(10), 1).unwrap();
    assert_eq!(p.queued, 0);
    assert_eq!(p.steps, 1);
    let ids = ["counter", "and", "delayed"].map(str::to_owned);
    live.refresh_at(&ids, ms(10)).unwrap();
    assert_eq!(live.results()["delayed"]["value"], true);
    assert_eq!(live.results()["and"]["value"], false);
    assert_eq!(live.results()["counter"]["value"], 0);
}

#[tokio::test]
async fn batch_completion_respects_the_precision_of_the_simulation_clock() {
    let engine = library(&["clock"]).await;
    let mut g = graph(json!([{"id":"t","kind":"clock"}]), &[]);
    g.simulation_hz = 120;
    let mut live = engine.live(&g).unwrap();
    let target = Duration::from_secs_f64(2. / 120.);
    let first = live.advance_to(target, 2).unwrap();
    assert!(!first.reached);
    assert_eq!(first.next, Some(2. / 120.));
    let before = live.advance_before(target, 1).unwrap();
    assert!(before.reached);
    assert_eq!(before.steps, 0);
    assert_eq!(before.time, 1. / 120.);
    let last = live.advance_to(target, 1).unwrap();
    assert!(last.reached);
    assert_eq!(last.steps, 1);
    assert_eq!(last.next, Some(0.025));
    assert_eq!(live.advance_to(target, 1).unwrap().steps, 0);
    let off_grid = live
        .advance_to(target + Duration::from_nanos(1), 1)
        .unwrap();
    assert_eq!(off_grid.tick, Some(2));
    assert_eq!(off_grid.steps, 0);
    let whole = live.advance_to(Duration::from_secs(60), 7200).unwrap();
    assert_eq!(whole.tick, Some(7200));
    assert_eq!(whole.time, 60.);
}

#[tokio::test]
async fn repeated_reads_and_failed_edits_do_not_shift_an_exact_tick() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "count",
            r#"export default {
        stateful:true, outputs:{sample:number(),t:number()},
        execute({previous}){return {sample:(previous?.outputs.sample ?? 0)+1,t:performance.now()}}
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!([{"id":"c","kind":"count"}]), &[]);
    g.simulation_hz = 120;
    let mut live = engine.live(&g).unwrap();
    let tick = Duration::from_secs_f64(1. / 120.);
    let p = live.advance_before(tick, 10).unwrap();
    assert_eq!(p.next, Some(1. / 120.));
    g.nodes[0].kind = "missing".into();
    assert!(live.update(&g).is_err());
    assert_eq!(live.advance_to(tick, 1).unwrap().steps, 1);
    let ids = ["c".into()];
    for _ in 0..3 {
        assert_eq!(live.advance_to(tick, 1).unwrap().steps, 0);
        live.present(&ids, None).unwrap();
        live.refresh_at(&ids, tick).unwrap();
        assert_eq!(live.results()["c"]["sample"], 2);
        assert_eq!(live.results()["c"]["t"], 1000. / 120.);
    }
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert_eq!(live.results()["c"]["sample"], 121);
}

#[tokio::test]
async fn a_full_delay_queue_fails_atomically_and_reset_clears_it() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "fast",
            r#"export default {
        stateful:true,outputs:{n:number()},
        execute({tick}){return {n:tick}}
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([
            {"id":"source","kind":"fast"},
            {"id":"wait","kind":"delay","config":{"ms":1000}}
        ]),
        &[("source", "n", "wait", "value")],
    );
    g.simulation_hz = 1_000_000;
    let mut live = engine.live(&g).unwrap();
    let p = live.advance_to(ms(1), 2000).unwrap();
    assert_eq!(p.queued, 1001);
    let error = live.advance_to(ms(66), 70000).unwrap_err().to_string();
    assert!(error.contains("queue full at wait"), "{error}");
    let rolled_back = live.advance_to(ms(1), 1).unwrap();
    assert_eq!(rolled_back.steps, 0);
    assert_eq!(rolled_back.queued, 1001);
    live.reset().unwrap();
    let initial = live.advance_to(ms(0), 1).unwrap();
    assert_eq!(initial.queued, 1);
    assert_eq!(initial.next, Some(0.000001));
}

#[tokio::test]
async fn retrying_a_failed_batch_preserves_out_of_order_deliveries_and_history() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "sequence",
            r#"export default {
        stateful:true, outputs:{value:number(),ms:number()},
        execute({tick}) {
            const n = Math.min(tick, 1023);
            const arrival = 5000 + (n*253)%1024;
            return {value:n,ms:(arrival-n)/1000};
        }
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "observe",
            r#"let failOnce = true;
    export default {
        stateful:true, inputs:{v:number()}, outputs:{count:number()},
        execute({inputs,tick,previous,changed}) {
            if (!changed("v")) return {count:previous?.outputs.count ?? 0};
            const n = previous.outputs.count;
            if (tick !== 5000+n || (inputs.v*253)%1024 !== n)
                throw Error("wrong value or order");
            if (n === 511 && failOnce) {
                failOnce = false;
                throw Error("stop midway");
            }
            return {count:n+1};
        }
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([
            {"id":"source","kind":"sequence"},
            {"id":"wait","kind":"delay"},
            {"id":"sink","kind":"observe"}
        ]),
        &[
            ("source", "value", "wait", "value"),
            ("source", "ms", "wait", "ms"),
            ("wait", "value", "sink", "v"),
        ],
    );
    g.simulation_hz = 1_000_000;
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run_at(ms(2)).unwrap()["sink"]["count"], 0);
    let error = plan.run_at(ms(7)).unwrap_err();
    assert!(error.to_string().contains("stop midway"), "{error}");
    assert_eq!(plan.run_at(ms(7)).unwrap()["sink"]["count"], 1024);
}

#[tokio::test]
async fn delay_samples_the_final_level_after_edits_at_one_paused_time() {
    let engine = library(&["button", "delay", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"button","kind":"button"},
            {"id":"wait","kind":"delay","config":{"ms":10}},
            {"id":"count","kind":"counter"}
        ]),
        &[
            ("button", "value", "wait", "value"),
            ("wait", "value", "count", "count"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(0), 1).unwrap();
    for _ in 0..3 {
        for pressed in [true, false] {
            g.nodes[0].config.insert("pressed".into(), json!(pressed));
            live.update(&g).unwrap();
            live.advance_to(ms(0), 1).unwrap();
        }
    }
    let first = live.advance_to(ms(10), 1).unwrap();
    assert_eq!(first.tick, Some(1));
    assert!(!first.reached);
    assert_eq!(first.next, Some(0.002));
    assert_eq!(first.queued, 1);
    let rest = live.advance_to(ms(10), 10).unwrap();
    assert!(rest.reached);
    assert_eq!(rest.steps, 9);
    live.refresh_at(&["count".into(), "wait".into()], ms(10))
        .unwrap();
    assert_eq!(live.results()["count"]["value"], 0);
    assert_eq!(live.results()["wait"]["value"], false);
}

#[tokio::test]
async fn independent_edges_that_arrive_together_through_delays_are_atomic() {
    let mut engine = library(&["test-window", "delay", "logic", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"a","kind":"test-window","config":{"start":0,"width":1}},
            {"id":"b","kind":"test-window","config":{"start":0.002,"width":1}},
            {"id":"left","kind":"delay","config":{"ms":2}},
            {"id":"right","kind":"delay","config":{"ms":1}},
            {"id":"and","kind":"logic"},
            {"id":"count","kind":"counter"}
        ]),
        &[
            ("a", "value", "left", "value"),
            ("b", "value", "right", "value"),
            ("left", "value", "and", "a"),
            ("right", "value", "and", "b"),
            ("and", "value", "count", "count"),
        ],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        assert_eq!(plan.run_at(ms(2)).unwrap()["left"]["value"], true);
        let values = plan.run_at(ms(3)).unwrap();
        assert_eq!(values["left"]["value"], false);
        assert_eq!(values["right"]["value"], true);
        assert_eq!(values["count"]["value"], 0);
        drop(plan);
        g.nodes.reverse();
    }
}

#[tokio::test]
async fn transport_retains_in_flight_values_and_invalidates_the_queue_after_a_rewire() {
    let engine = library(&["number", "relay", "delay"]).await;
    let mut g = graph(
        json!([
           {"id":"n","kind":"number","config":{"value":1}},
           {"id":"other","kind":"number","config":{"value":5}},
           {"id":"wait","kind":"delay","config":{"ms":10}}
        ]),
        &[("n", "value", "wait", "value")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["wait".to_owned()];
    for i in 0..3 {
        live.advance_before(ms(i), 20).unwrap();
        g.nodes[0].config.insert("value".into(), json!(i + 1));
        live.update(&g).unwrap();
        assert_eq!(live.advance_to(ms(i), 20).unwrap().queued, i as usize + 1);
    }
    for (t, v) in [(10, 1), (11, 2)] {
        live.refresh_at(&ids, ms(t)).unwrap();
        assert_eq!(live.results()["wait"]["value"], v);
    }
    g.connections[0].from.node = "other".into();
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(12)).unwrap();
    assert!(live.results()["wait"]["value"].is_null());
    live.refresh_at(&ids, ms(21)).unwrap();
    assert!(live.results()["wait"]["value"].is_null());
    live.refresh_at(&ids, ms(22)).unwrap();
    assert_eq!(live.results()["wait"]["value"], 5);
}

#[tokio::test]
async fn a_long_feedback_path_learns_one_anchor_type_and_propagates_the_seed() {
    use gemma::{Connection, Endpoint, Node};
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "anchor",
            r#"export default {
      delay:"ms",inputs:{n:number(),ms:input(number(),1)},outputs:{n:number()},execute:({inputs})=>({n:inputs.n ?? 9})
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "pass",
            r#"export default {
      inputs:{n:any()},outputs:({shapes})=>({n:shapes.n}),execute:({inputs})=>inputs
    }"#,
        )
        .await
        .unwrap();
    let count = 4096;
    let mut g = Graph {
        simulation_hz: 1000,
        ..Graph::default()
    };
    let port = |i: usize| Endpoint {
        node: i.to_string(),
        port: "n".into(),
    };
    for i in 0..count {
        let kind = if i == 0 { "anchor" } else { "pass" };
        g.nodes.push(Node {
            id: i.to_string(),
            kind: kind.into(),
            config: Default::default(),
            pinned_inputs: Default::default(),
            input_groups: Default::default(),
        });
        g.connections.push(Connection {
            from: port(i),
            to: port((i + 1) % count),
        });
    }
    let mut plan = engine.compile(&g).unwrap();
    assert!(
        plan.interfaces()
            .values()
            .all(|spec| spec.outputs["n"] == Shape::Number)
    );
    assert!(
        plan.run_at(ms(1))
            .unwrap()
            .values()
            .all(|out| out["n"] == 9)
    );
}

#[tokio::test]
async fn recursive_objects_are_rejected_but_shared_subshapes_are_finite() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "pair",
            r#"const point=vector(2);
        export default {outputs:{pair:tuple(point,point)}};"#,
        )
        .await
        .unwrap();
    let g = graph(json!([{"id":"x","kind":"pair"}]), &[]);
    assert!(engine.check(&g).is_ok());
    let source = r#"export default {outputs:()=>{const s=struct({});s.fields.tail=s;return {s}}};"#;
    engine.register("loop", source).await.unwrap();
    let g = graph(json!([{"id":"x","kind":"loop"}]), &[]);
    let e = engine.check(&g).unwrap_err().to_string();
    assert!(e.contains("recursive type"), "{e}");
    engine
        .register(
            "double",
            r#"export default {
      inputs:{x:any()}, outputs:({shapes})=>({y:tuple(shapes.x,shapes.x)})
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([{"id":"x","kind":"double"},{"id":"d","kind":"delay"}]),
        &[("x", "y", "d", "value"), ("d", "value", "x", "x")],
    );
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::FeedbackType(_)))
    ));
}

#[tokio::test]
async fn a_name_from_an_older_file_follows_the_rules_of_a_cable() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "inc",
            r#"export default {
      inputs:{x:input(number(),42)},outputs:{y:number(),done:boolean()},
      execute:({inputs})=>{const y=Math.min((inputs.x ?? 0)+1,3); return {y,done:y===3}}
    }"#,
        )
        .await
        .unwrap();
    let named = |node: &str, port: &str| -> Graph {
        serde_json::from_value(json!({
          "simulation_hz": 1000,
          "nodes":[
            {"id":"f","kind":"inc"},{"id":"other","kind":"inc"},
            {"id":"d","kind":"delay","config":{"ms":1}}
          ],
          "globals":{"Return":{"node":node,"port":port}},
          "bindings":{"f":{"x":"Return"}},
          "connections":[{"from":{"node":"f","port":"y"},"to":{"node":"d","port":"value"}}]
        }))
        .unwrap()
    };
    assert_eq!(
        engine
            .compile(&named("d", "value"))
            .unwrap()
            .run_at(ms(2))
            .unwrap()["f"]["y"],
        3
    );
    let mut error = |node, port| match engine.check(&named(node, port)) {
        Err(Error::Graph(e)) => e,
        other => panic!("{node}.{port}: {other:?}"),
    };
    assert!(matches!(error("f", "y"), GraphError::InstantFeedback(_)));
    assert!(matches!(
        error("other", "done"),
        GraphError::Mismatch { .. }
    ));
    assert!(matches!(
        error("other", "gone"),
        GraphError::UnknownOutput(_)
    ));
    assert!(matches!(error("lost", "y"), GraphError::UnknownNode(_)));
}

#[tokio::test]
async fn closing_a_live_loop_does_not_recirculate_the_old_open_input() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "pass",
            r#"export default {
        inputs:{x:input(number(),42)}, outputs:{y:number()}, execute:({inputs})=>({y:inputs.x})
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"a","kind":"pass"},{"id":"b","kind":"pass"},{"id":"d","kind":"delay","config":{"ms":1}}]),
        &[("a", "y", "b", "x"), ("b", "y", "d", "value")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["a", "b"].map(str::to_owned);
    live.refresh_at(&ids, ms(0)).unwrap();
    assert_eq!(live.results()["b"]["y"], 42);
    g.connections.push(
        serde_json::from_value(
            json!({"from":{"node":"d","port":"value"},"to":{"node":"a","port":"x"}}),
        )
        .unwrap(),
    );
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(3)).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    for id in ids {
        assert!(live.results()[&id]["y"].is_null());
    }
}

#[tokio::test]
async fn feedback_preserves_declared_finite_vector_choices() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "choices",
            r#"export default {
        inputs:{x:union(vector(2),vector(3))},outputs:{y:union(vector(2),vector(3))},
        execute:({inputs})=>({y:inputs.x ?? [1,2]})
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([{"id":"a","kind":"choices"},{"id":"d","kind":"delay"}]),
        &[("a", "y", "d", "value"), ("d", "value", "a", "x")],
    );
    let mut plan = engine.compile(&g).unwrap();
    assert!(matches!(
        plan.interfaces()["a"].outputs["y"],
        Shape::Union { .. }
    ));
    assert_eq!(plan.run_at(ms(0)).unwrap()["a"]["y"], json!([1, 2]));
}

#[tokio::test]
async fn a_sub_tick_window_opens_only_if_a_tick_lands_in_it() {
    let mut engine = library(&["test-window", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"pulse","kind":"test-window","config":{"start":0.000005,"width":0.003}},
            {"id":"count","kind":"counter"}
        ]),
        &[("pulse", "value", "count", "count")],
    );
    for (hz, seen) in [(1000, false), (1_000_000, true)] {
        g.simulation_hz = hz;
        let mut plan = engine.compile(&g).unwrap();
        for us in [4, 5, 6, 7, 8, 1000, 6] {
            let sample = plan.run_at(Duration::from_micros(us)).unwrap();
            assert_eq!(sample["pulse"]["value"], seen && (5..8).contains(&us));
            assert_eq!(sample["count"]["value"], i32::from(seen && us >= 5));
        }
    }
}

#[tokio::test]
async fn a_hidden_counter_keeps_time_when_the_requested_outputs_change() {
    let engine = library(&["test-window", "counter", "number", "relay"]).await;
    let g = graph(
        json!([
            {"id":"window","kind":"test-window","config":{"start":0.01,"width":1}},
            {"id":"c","kind":"counter"},
            {"id":"n","kind":"number"}
        ]),
        &[("window", "value", "c", "count")],
    );
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&["n".into()], ms(100)).unwrap();
    assert_eq!(live.results().len(), 1);
    live.refresh_at(&["c".into()], ms(100)).unwrap();
    assert_eq!(live.results()["c"]["value"], 1);
}

fn oscillator() -> Graph {
    let mut g = graph(
        json!([
            {"id":"clock","kind":"clock"},
            {"id":"wait","kind":"delay","config":{"ms":250}},
            {"id":"seed","kind":"boolean","config":{"value":false}},
            {"id":"level","kind":"switch","config":{"choices":[null,null]}},
            {"id":"invert","kind":"logic","config":{"op":"NOT"}},
            {"id":"rises","kind":"counter"},
            {"id":"last","kind":"sample"}
        ]),
        &[
            ("seed", "value", "level", "case1"),
            ("wait", "value", "level", "case0"),
            ("level", "value", "invert", "a"),
            ("invert", "value", "wait", "value"),
            ("level", "value", "rises", "count"),
            ("level", "value", "last", "trigger"),
            ("clock", "value", "last", "value"),
        ],
    );
    g.simulation_hz = 120;
    g
}

#[tokio::test]
async fn an_oscillator_counts_every_edge_even_in_one_jump() {
    let mut g = oscillator();
    let mut engine = window_engine().await;
    let result = engine.compile(&g).unwrap().run_at(ms(2000)).unwrap();
    assert_eq!(result["level"]["value"], false);
    assert_eq!(result["rises"]["value"], 4);
    assert_eq!(result["last"]["value"], 1.75);
    let ids = ["rises".into(), "last".into()];
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&ids, ms(250)).unwrap();
    assert_eq!(live.results()["rises"]["value"], 1);
    g.nodes[1].config.insert("ms".to_owned(), json!(0));
    assert!(matches!(
        live.update(&g),
        Err(Error::Graph(GraphError::InstantFeedback(_)))
    ));
    live.refresh_at(&ids, ms(750)).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["rises"]["value"], 2);
    assert_eq!(live.results()["last"]["value"], 0.75);
}

#[tokio::test]
async fn watchdog_quarantines_a_clock_that_stalls_after_the_first_step() {
    let mut engine = Engine::for_editor(include_str!("../src/prelude.js"), ms(120)).unwrap();
    engine
        .register(
            "slow",
            r#"export default {
        config:{blocked:true}, outputs:{time:number()},
        execute({config}) {
            const time = performance.now();
            if (time > 0 && config.blocked) while (true) {}
            return {time};
        }
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!([{"id":"s","kind":"slow"}]), &[]);
    let ids = ["s".into()];
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(0), 1).unwrap();
    let p = live.advance_to(ms(10), 1).unwrap();
    assert!(p.next.is_some());
    let report = live.present(&ids, None).unwrap();
    assert!(
        report
            .errors
            .get("s")
            .is_some_and(|error| error.contains("timed out")),
        "{:?}",
        report.errors
    );
    g.nodes[0].config.insert("blocked".into(), json!(false));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(20)).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["s"]["time"], 20);
}

fn narrow_window() -> Graph {
    graph(
        json!([
            {"id":"clock","kind":"clock"},
            {"id":"a","kind":"compare","config":{"op":"≥"}},
            {"id":"b","kind":"compare","config":{"op":"<"}},
            {"id":"from","kind":"number","config":{"value":0.039}},
            {"id":"to","kind":"number","config":{"value":0.041}},
            {"id":"signal","kind":"logic"},
            {"id":"n","kind":"counter"},
            {"id":"capture","kind":"sample"},
            {"id":"previous","kind":"previous"},
            {"id":"transport","kind":"delay","config":{"ms":2}},
            {"id":"kick","kind":"compare","config":{"op":"<"}},
            {"id":"exact","kind":"alarm","config":{"time":0.039,"width":2}},
            {"id":"edges","kind":"counter"},
            {"id":"rise","kind":"sample"}
        ]),
        &[
            ("clock", "value", "a", "a"),
            ("clock", "value", "b", "a"),
            ("from", "value", "a", "b"),
            ("to", "value", "b", "b"),
            ("a", "value", "signal", "a"),
            ("b", "value", "signal", "b"),
            ("signal", "value", "n", "count"),
            ("signal", "value", "capture", "trigger"),
            ("clock", "value", "capture", "value"),
            ("clock", "value", "previous", "value"),
            ("clock", "value", "transport", "value"),
            ("clock", "value", "kick", "a"),
            ("from", "value", "kick", "b"),
            ("kick", "value", "exact", "start"),
            ("exact", "value", "edges", "count"),
            ("exact", "value", "rise", "trigger"),
            ("clock", "value", "rise", "value"),
        ],
    )
}

async fn window_engine() -> Engine {
    library(&[
        "number", "clock", "sample", "compare", "logic", "counter", "previous", "delay", "alarm",
        "boolean", "switch",
    ])
    .await
}

#[tokio::test]
async fn shutter_times_do_not_change_history() {
    let mut engine = window_engine().await;
    let mut g = narrow_window();
    let other = ["transport", "kick", "exact", "edges", "rise"];
    g.nodes.retain(|node| !other.contains(&node.id.as_str()));
    g.connections
        .retain(|wire| !other.contains(&wire.to.node.as_str()));
    let reference = engine.compile(&g).unwrap().run_at(ms(1000)).unwrap();
    assert_eq!(reference["n"]["value"], 1);
    for (num, den) in [(24, 1), (25, 1), (30, 1), (60, 1), (30000, 1001), (240, 1)] {
        let mut plan = engine.compile(&g).unwrap();
        for i in 0..=num / den {
            let t = Duration::from_secs_f64(f64::from(i * den) / f64::from(num));
            let sample = plan.run_at(t).unwrap();
            if t == ms(40) {
                assert_eq!(sample["signal"]["value"], true);
                assert_eq!(sample["clock"]["value"], 0.04);
                assert_eq!(sample["previous"]["value"], 0.039);
            }
        }
        assert_eq!(plan.run_at(ms(1000)).unwrap(), reference, "{num}/{den} fps");
    }
}

#[tokio::test]
async fn unrelated_delays_and_windows_do_not_change_the_sample_clock() {
    let mut engine = window_engine().await;
    let g = narrow_window();
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(ms(40)).unwrap();
    assert_eq!(sample["signal"]["value"], true);
    assert_eq!(sample["exact"]["value"], true);
    assert_eq!(sample["n"]["value"], 1);
    assert_eq!(sample["clock"]["value"], 0.04);
    assert_eq!(sample["capture"]["value"], 0.039);
    assert_eq!(sample["edges"]["value"], 1);
    assert_eq!(sample["rise"]["value"], 0.039);
    assert_eq!(sample["transport"]["value"], 0.038);
    let end = plan.run_at(ms(1000)).unwrap();
    assert_eq!(end["n"]["value"], 1);
    assert_eq!(end["previous"]["value"], 0.999);
}

#[tokio::test]
async fn pure_animation_seeks_directly_and_failed_observations_do_not_commit() {
    let mut engine = library(&["clock", "previous"]).await;
    engine
        .register(
            "draw",
            r#"export default {
        inputs:{x:number()}, outputs:{v:number()},
        execute({inputs:{x}}) {
            if (x === 0.04) throw Error("bad exposure");
            if (x === 0.025 || (x > 1 && x < 36000)) throw Error("unrequested render");
            return {v:x*3};
        }
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([
            {"id":"t","kind":"clock"}, {"id":"draw","kind":"draw"}
        ]),
        &[("t", "value", "draw", "x")],
    );
    let mut plan = engine.compile(&g).unwrap();
    for t in [36000000, 5, 36000001, 0, 17, 17] {
        let sample = plan.run_at(ms(t)).unwrap();
        assert_eq!(sample["draw"]["v"], t as f64 / 1000. * 3.);
    }
    drop(plan);
    g.nodes
        .push(serde_json::from_value(json!({"id":"history","kind":"previous"})).unwrap());
    g.connections.push(
        serde_json::from_value(json!({
            "from":{"node":"t","port":"value"},"to":{"node":"history","port":"value"}
        }))
        .unwrap(),
    );
    let mut plan = engine.compile(&g).unwrap();
    let start = plan.run_at(ms(20)).unwrap();
    assert!(
        plan.run_at(ms(40))
            .unwrap_err()
            .to_string()
            .contains("bad exposure")
    );
    assert_eq!(plan.run_at(ms(20)).unwrap(), start);
    let end = plan.run_at(ms(42)).unwrap();
    assert_eq!(end["history"]["value"], 0.041);
    assert!(plan.run_at(ms(40)).is_err());
    assert_eq!(plan.run_at(ms(42)).unwrap(), end);
}

#[tokio::test]
async fn live_sampling_and_edits_cannot_inject_clock_ticks() {
    let mut engine = window_engine().await;
    engine
        .register(
            "probe",
            r#"export default {
        stateful:true,
        outputs:{time:number(), frame:number(), delta:number(), samples:number()},
        execute({previous,frame,delta}) {
            const time = performance.now() / 1000;
            return {time,frame,delta,samples:(previous?.outputs.samples ?? 0)+1};
        },
        display:[ui.plot(ui.output("time"))]
    }"#,
        )
        .await
        .unwrap();
    let mut g = narrow_window();
    g.nodes
        .push(serde_json::from_value(json!({"id":"probe","kind":"probe"})).unwrap());
    let ids = g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    let reference = engine.compile(&g).unwrap().run_at(ms(1000)).unwrap();
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&ids, ms(40)).unwrap();
    let shown = live.results().clone();
    assert_eq!(shown["signal"]["value"], true);
    assert_eq!(
        shown["probe"],
        serde_json::from_value::<gemma::Values>(
            json!({"time":0.04,"frame":40,"delta":0.001,"samples":41})
        )
        .unwrap()
    );
    let endpoint = serde_json::from_value(json!({"node":"clock","port":"value"})).unwrap();
    for _ in 0..4 {
        live.refresh_at(&ids, ms(40)).unwrap();
        assert_eq!(live.results(), &shown);
        let view = live.present(&ids, Some(&endpoint)).unwrap();
        assert_eq!(view.sample.as_deref(), Some("0.04"));
        assert_eq!(
            view.displays["probe"]["plots"]["output:time"],
            json!([0.04])
        );
    }
    let w = g.nodes.iter_mut().find(|n| n.id == "exact").unwrap();
    w.config.insert("width".into(), json!(2.5));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(40)).unwrap();
    assert_eq!(live.results(), &shown);
    assert!(live.refresh_at(&ids, ms(20)).is_err());
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results(), &reference);
    assert_eq!(live.results()["probe"]["samples"], 1001);
    assert_eq!(live.results()["probe"]["frame"], 1000);
}

#[tokio::test]
async fn mixed_feedback_agrees_across_seeks_subsamples_and_live_step_budgets() {
    let mut g = oscillator();
    g.simulation_hz = 1000;
    g.nodes[1].config.insert("ms".into(), json!(7.25));
    let other = narrow_window();
    assert_eq!(other.nodes[0].id, "clock");
    g.nodes.extend(other.nodes.into_iter().skip(1));
    g.connections.extend(other.connections);
    let ids = g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    let mut engine = window_engine().await;
    let mut plan = engine.compile(&g).unwrap();
    let mut seed = 825_u32;
    let mut times = vec![
        0, 7249, 7250, 7251, 7999, 8000, 8001, 8333, 39000, 40000, 41000, 290000, 500000,
    ];
    times.extend((0..96).map(|_| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        u64::from(seed) % 500000
    }));
    let mut expected = std::collections::BTreeMap::new();
    for &us in &times {
        let sample = plan.run_at(Duration::from_micros(us)).unwrap();
        let transitions = us / 8000;
        let rises = transitions.div_ceil(2);
        assert_eq!(sample["rises"]["value"], rises, "at {us} µs");
        assert_eq!(sample["level"]["value"], transitions % 2 == 1);
        assert_eq!(sample["n"]["value"], u64::from(us >= 39000));
        assert_eq!(sample["edges"]["value"], u64::from(us >= 39000));
        assert_eq!(sample["clock"]["value"], (us / 1000) as f64 / 1e3);
        if rises > 0 {
            assert_eq!(
                sample["last"]["value"],
                ((2 * rises - 1) * 8000) as f64 / 1e6
            );
        }
        expected.insert(us, sample);
    }
    drop(plan);
    g.nodes.reverse();
    g.connections.reverse();
    let mut live = engine.live(&g).unwrap();
    for budget in [1, 3, 17, 1000] {
        live.reset().unwrap();
        for (&us, sample) in &expected {
            let target = Duration::from_micros(us);
            loop {
                let progress = live.advance_to(target, budget).unwrap();
                assert!(progress.steps <= budget);
                if progress.reached {
                    break;
                }
                assert_eq!(progress.steps, budget);
                live.present(&["level".into()], None).unwrap();
            }
            live.refresh_at(&ids, target).unwrap();
            assert!(live.errors().is_empty());
            assert_eq!(live.results(), sample, "budget {budget} at {us} µs");
        }
    }
}

#[tokio::test]
async fn a_stateful_integrator_accounts_for_each_microsecond_once() {
    let mut engine = library(&["test-window", "button"]).await;
    engine
        .register(
            "integrator",
            r#"export default {
        stateful:true,
        inputs:{gate:boolean(), pressed:boolean()},
        outputs:{total:number(), dt:number()},
        execute({previous,delta}) {
            const dt = Math.round(delta*1e6);
            return {total:(previous?.outputs.total ?? 0)+dt, dt};
        }
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([
            {"id":"clock","kind":"integrator"},
            {"id":"gate","kind":"test-window","config":{"start":0.003,"width":1}},
            {"id":"button","kind":"button"}
        ]),
        &[
            ("gate", "value", "clock", "gate"),
            ("button", "value", "clock", "pressed"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["clock".into()];
    for (at, total, dt) in [(0, 0, 0), (3, 3000, 1000), (4, 4000, 1000), (6, 6000, 1000)] {
        live.refresh_at(&ids, ms(at)).unwrap();
        assert_eq!(live.results()["clock"]["total"], total);
        assert_eq!(live.results()["clock"]["dt"], dt);
    }
    for pressed in [true, false] {
        g.nodes[2].config.insert("pressed".into(), json!(pressed));
        live.update(&g).unwrap();
        live.refresh_at(&ids, ms(6)).unwrap();
        assert_eq!(live.results()["clock"]["total"], 6000);
        assert_eq!(live.results()["clock"]["dt"], 1000);
    }
    live.refresh_at(&ids, Duration::from_micros(8333)).unwrap();
    assert_eq!(live.results()["clock"]["total"], 8000);
    assert_eq!(live.results()["clock"]["dt"], 1000);
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert_eq!(live.results()["clock"]["total"], 1000000);
}

#[test]
fn split_legacy_clock_keeps_live_and_captured_outputs_separate() {
    let mut g: Graph = serde_json::from_value(json!({
        "simulation_hz": 1000,
        "nodes":[
            {"id":"clock","kind":"@gemma/signals#time"},
            {"id":"clock-clock","kind":"@gemma/signals#boolean"},
            {"id":"edge","kind":"@gemma/signals#pulse-window","config":{"start":0.039,"width":2}},
            {"id":"sink","kind":"@gemma/signals#delay","config":{"ms":0}}
        ],
        "connections":[
            {"from":{"node":"edge","port":"value"},"to":{"node":"clock","port":"enabled"}},
            {"from":{"node":"clock","port":"time"},"to":{"node":"sink","port":"value"}}
        ],
        "globals":{"Stamp":{"node":"clock","port":"captured"},"Now":{"node":"clock","port":"time"}}
    }))
    .unwrap();
    assert_eq!(g.connections[1].from.node, "clock-clock_");
    assert_eq!(
        std::mem::take(&mut g.notes),
        [
            "The name Now is gone. It stood for clock-clock_.value.",
            "The name Stamp is gone. It stood for clock.value."
        ]
    );
    assert_eq!(
        serde_json::from_value::<Graph>(serde_json::to_value(&g).unwrap()).unwrap(),
        g
    );
    let project = gemma::Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let engine = project.engine(&g).unwrap();
    let mut live = engine.live(&g).unwrap();
    let ids = ["clock".into(), "sink".into()];
    g.nodes[2].config.insert("startPressed".into(), true.into());
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(0)).unwrap();
    g.nodes[2]
        .config
        .insert("startPressed".into(), false.into());
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(100)).unwrap();
    let end = live.results();
    assert_eq!(end["sink"]["value"], 0.1);
    assert_eq!(end["clock"]["value"], 0.039);
}

#[tokio::test]
async fn direct_forwarded_transformed_and_delayed_clocks_sample_the_same_tick() {
    let mut engine = library(&[
        "number",
        "relay",
        "sample",
        "test-window",
        "hold",
        "delay",
        "previous",
        "counter",
        "@gemma/motion#clock",
    ])
    .await;
    engine
        .register(
            "scale",
            r#"export default {
        inputs:{x:number()}, outputs:{v:number(), brief:boolean()},
        execute:({inputs:{x}})=>({v:x*2,brief:x>=0.039&&x<0.041})
    }"#,
        )
        .await
        .unwrap();
    let g: Graph = serde_json::from_value(json!({
      "simulation_hz": 1000,
      "nodes":[
        {"id":"clock","kind":"relay"},
        {"id":"scale","kind":"scale"},
        {"id":"zero","kind":"delay","config":{"ms":0}},
        {"id":"late","kind":"delay","config":{"ms":2}},
        {"id":"window","kind":"test-window","config":{"start":0.039,"width":2}},
        {"id":"unrelated","kind":"test-window","config":{"start":0.0395,"width":0.25}},
        {"id":"direct","kind":"sample"},{"id":"via","kind":"sample"},
        {"id":"alias","kind":"sample"},{"id":"h","kind":"hold"},
        {"id":"before","kind":"previous"},{"id":"n","kind":"counter"},
        {"id":"bit","kind":"sample"},{"id":"delayed","kind":"sample"}
      ],
      "globals":{"Double":{"node":"scale","port":"v"},"Gate":{"node":"window","port":"value"}},
      "bindings":{
        "clock":{"value":"Time"},"direct":{"value":"Time","trigger":"Gate"},
        "via":{"trigger":"Gate"},"alias":{"value":"Double","trigger":"Gate"},
        "bit":{"trigger":"Gate"},"h":{"value":"Double","enabled":"Gate"},
        "delayed":{"trigger":"Gate"}
      },
      "connections":[
        {"from":{"node":"clock","port":"value"},"to":{"node":"scale","port":"x"}},
        {"from":{"node":"clock","port":"value"},"to":{"node":"zero","port":"value"}},
        {"from":{"node":"zero","port":"value"},"to":{"node":"via","port":"value"}},
        {"from":{"node":"clock","port":"value"},"to":{"node":"late","port":"value"}},
        {"from":{"node":"late","port":"value"},"to":{"node":"delayed","port":"value"}},
        {"from":{"node":"scale","port":"brief"},"to":{"node":"bit","port":"value"}},
        {"from":{"node":"scale","port":"brief"},"to":{"node":"n","port":"count"}},
        {"from":{"node":"scale","port":"v"},"to":{"node":"before","port":"value"}}
      ]
    }))
    .unwrap();
    let mut plan = engine.compile(&g).unwrap();
    for t in [100, 40, 39, 40, 41, 100] {
        let values = plan.run_at(ms(t)).unwrap();
        assert_eq!(values["direct"]["value"], 0.039);
        assert_eq!(values["via"]["value"], 0.039);
        assert_eq!(values["alias"]["value"], 0.078);
        assert_eq!(values["h"]["value"], if t == 39 { 0.078 } else { 0.08 });
        assert_eq!(values["bit"]["value"], true);
        assert_eq!(values["n"]["value"], 1);
        assert_eq!(values["delayed"]["value"], 0.037);
        if t == 40 {
            assert_eq!(values["before"]["value"], 0.078);
        }
    }
}

#[tokio::test]
async fn off_grid_reads_show_the_last_tick_of_pure_and_stateful_clocks() {
    let mut engine = library(&["test-window"]).await;
    for (kind, stateful) in [("pure", false), ("stored", true)] {
        engine
            .register(
                kind,
                &format!(
                    r#"export default {{
            stateful:{stateful},
            outputs:{{v:number()}}, execute:()=>({{v:performance.now()*2}})
        }}"#
                ),
            )
            .await
            .unwrap();
    }
    engine
        .register(
            "probe",
            r#"export default {
        stateful:true, inputs:{gate:boolean(), x:input(number(),0), y:number()},
        outputs:{x:number(),y:number()},
        execute:({inputs:{gate,x,y},previous})=>gate ? {x,y} : previous?.outputs ?? null
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([
            {"id":"p","kind":"pure"},{"id":"s","kind":"stored"},
            {"id":"window","kind":"test-window","config":{"start":0.039,"width":2}},
            {"id":"result","kind":"probe"}
        ]),
        &[
            ("window", "value", "result", "gate"),
            ("p", "v", "result", "x"),
            ("s", "v", "result", "y"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["result".into()];
    live.refresh_at(&ids, Duration::from_micros(39500)).unwrap();
    assert_eq!(live.displays(&ids).unwrap()["result"]["driven"]["x"], 78);
    assert_eq!(live.results()["result"]["x"], 78);
    assert_eq!(live.results()["result"]["y"], 78);
    live.refresh_at(&ids, ms(60)).unwrap();
    assert_eq!(live.results()["result"]["x"], 80);
    assert_eq!(live.results()["result"]["y"], 80);
}

#[tokio::test]
async fn selecting_a_clock_with_the_same_starting_value_changes_future_samples() {
    let mut engine = library(&["number", "clock", "switch", "delay", "counter"]).await;
    engine
        .register(
            "window",
            r#"export default {
        inputs:{time:number()}, outputs:{value:boolean()},
        execute:({inputs:{time}})=>({value:time>=0.039 && time<0.042})
    }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!([
            {"id":"selector","kind":"switch","config":{"index":"case0"}},
            {"id":"clock","kind":"clock"},
            {"id":"width","kind":"number","config":{"value":0}},
            {"id":"wire","kind":"delay"},
            {"id":"window","kind":"window"},
            {"id":"n","kind":"counter"}
        ]),
        &[
            ("width", "value", "selector", "case0"),
            ("clock", "value", "selector", "case1"),
            ("width", "value", "wire", "ms"),
            ("selector", "value", "wire", "value"),
            ("wire", "value", "window", "time"),
            ("window", "value", "n", "count"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["n".into()];
    live.refresh_at(&ids, ms(0)).unwrap();
    g.nodes[0].config.insert("index".into(), json!("case1"));
    live.update(&g).unwrap();
    live.advance_to(ms(39), 100).unwrap();
    let contact = serde_json::from_value(json!({"node":"selector","port":"value"})).unwrap();
    assert_eq!(
        live.present(&ids, Some(&contact))
            .unwrap()
            .sample
            .as_deref(),
        Some("0.039")
    );
    live.refresh_at(&ids, ms(100)).unwrap();
    assert_eq!(live.results()["n"]["value"], 1);

    live.reset().unwrap();
    live.refresh_at(&ids, ms(0)).unwrap();
    g.nodes[0].config.insert("index".into(), json!("case0"));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(100)).unwrap();
    assert_eq!(live.results()["n"]["value"], 0);
}

#[tokio::test]
async fn an_inactive_switch_contact_cannot_add_clock_samples() {
    let mut engine = library(&["test-window", "switch", "previous", "clock"]).await;
    let g = graph(
        json!([
            {"id":"event","kind":"test-window","config":{"start":0.039,"width":2}},
            {"id":"clock","kind":"clock"},
            {"id":"route","kind":"switch","config":{"index":"case0"}},
            {"id":"direct","kind":"previous"},
            {"id":"routed","kind":"previous"}
        ]),
        &[
            ("clock", "value", "direct", "value"),
            ("clock", "value", "route", "case0"),
            ("event", "value", "route", "case1"),
            ("route", "value", "routed", "value"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    for (at, value) in [(40, 0.039), (42, 0.041)] {
        let results = plan.run_at(ms(at)).unwrap();
        assert_eq!(results["direct"]["value"], value);
        assert_eq!(results["routed"]["value"], value);
    }
}

#[tokio::test]
async fn the_rate_round_trips_and_only_a_successful_rate_change_resets_history() {
    let engine = library(&["number", "relay", "delay"]).await;
    let mut g: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"n","kind":"number","config":{"value":1}},
                 {"id":"d","kind":"delay","config":{"ms":2}}],
        "connections":[{"from":{"node":"n","port":"value"},"to":{"node":"d","port":"value"}}]
    }))
    .unwrap();
    assert_eq!(g.simulation_hz, 120);
    assert_eq!(g.simulation_hz, Graph::default().simulation_hz);
    assert!(
        serde_json::to_value(&g)
            .unwrap()
            .get("simulation_hz")
            .is_none()
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["d".into()];
    for _ in 0..3 {
        live.render(&ids).unwrap();
        live.present(&ids, None).unwrap();
    }
    let first = live.step().unwrap();
    assert_eq!((first.tick, first.time, first.queued), (Some(0), 0., 1));
    for hz in [0, gemma::MAX_SIMULATION_HZ + 1] {
        g.simulation_hz = hz;
        assert!(
            matches!(live.update(&g), Err(Error::Graph(GraphError::SimulationRate(n))) if n == hz)
        );
        assert_eq!(live.simulation_hz(), 120);
    }
    g.simulation_hz = 120;
    live.update(&g).unwrap();
    assert_eq!(live.step().unwrap().tick, Some(1));
    live.refresh_at(&ids, ms(9)).unwrap();
    assert_eq!(live.results()["d"]["value"], 1);
    g.simulation_hz = 125;
    g.nodes[0].config.insert("value".into(), 2.into());
    let saved = serde_json::to_value(&g).unwrap();
    assert_eq!(saved["simulation_hz"], 125);
    let restored: Graph = serde_json::from_value(saved).unwrap();
    assert_eq!(restored, g);
    live.update(&restored).unwrap();
    assert!(live.results().is_empty());
    let first = live.step().unwrap();
    assert_eq!(
        (first.tick, first.next, first.queued),
        (Some(0), Some(0.008), 1)
    );
    live.refresh_at(&ids, ms(7)).unwrap();
    assert_eq!(live.results()["d"]["value"], Value::Null);
    live.refresh_at(&ids, ms(8)).unwrap();
    assert_eq!(live.results()["d"]["value"], 2);
}

#[tokio::test]
async fn state_is_private_frozen_and_committed_once_per_tick_including_on_constant_inputs() {
    let mut engine = Engine::new().unwrap();
    engine.register("memory",r#"export default {
        stateful:true, config:{amount:1}, outputs:{sum:number(), n:number(), at:number()},
        execute({config, tick, frame, delta, simulationHz, previous, saveState, changed}) {
            const time = performance.now();
            if (tick !== frame || time !== tick * 1000 / simulationHz || delta !== (tick ? 1 / simulationHz : 0))
                throw Error("wrong clock");
            if (previous && (!Object.isFrozen(previous) || !Object.isFrozen(previous.state.values)))
                throw Error("mutable state");
            if (changed("anything")) throw Error("unexpected input");
            const sum = (previous?.state.values[0] ?? 0) + config.amount;
            const values = [sum];
            saveState({values});
            values[0] = -1;
            return {sum, n:tick, at:time};
        }
    }"#).await.unwrap();
    let mut g = graph(
        json!([
            {"id":"a","kind":"memory"},{"id":"b","kind":"memory","config":{"amount":3}}
        ]),
        &[],
    );
    g.simulation_hz = 60;
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["a"]["sum"], 1);
    for i in [1, 2, 20, 20, 59, 0, 1, 59] {
        let frame = plan
            .run_at(Duration::from_secs_f64((i as f64 + 0.7) / 60.))
            .unwrap();
        assert_eq!(frame["a"]["sum"], i + 1);
        assert_eq!(frame["b"]["sum"], 3 * (i + 1));
        assert_eq!(frame["a"]["n"], i);
        assert_eq!(frame["b"]["at"], i as f64 * 1000. / 60.);
    }
    assert_eq!(plan.run().unwrap()["a"]["at"], 1000);
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    let ids = ["a".into()];
    live.render(&ids).unwrap();
    assert_eq!(live.step().unwrap().tick, Some(0));
    live.refresh_at(&ids, ms(10)).unwrap();
    for _ in 0..4 {
        live.render(&ids).unwrap();
        live.present(&ids, None).unwrap();
    }
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["a"]["sum"], 2);
    assert_eq!(live.results()["a"]["n"], 1);
}

#[tokio::test]
async fn positive_durations_round_up_once_for_delays_and_edge_pulses() {
    let mut engine = library(&["test-window", "delay", "rising-edge"]).await;
    for hz in [60, 120, 240, 1000, 44100] {
        for (width, ticks) in [(0.001, 1), (1000. / hz as f64, 1), (1001. / hz as f64, 2)] {
            let mut g = graph(
                json!([
                    {"id":"source","kind":"test-window","config":{"start":1. / hz as f64,"width":1000}},
                    {"id":"d","kind":"delay","config":{"ms":width}},
                    {"id":"rise","kind":"rising-edge","config":{"width":width}}
                ]),
                &[
                    ("source", "value", "d", "value"),
                    ("source", "value", "rise", "value"),
                ],
            );
            g.simulation_hz = hz;
            let mut plan = engine.compile(&g).unwrap();
            for i in 0..=3 {
                let row = plan.run().unwrap();
                assert_eq!(
                    row["rise"]["value"],
                    i > 0 && i <= ticks,
                    "at {i}, {hz} Hz, {width} ms"
                );
                let delayed = if i < ticks {
                    Value::Null
                } else {
                    json!(i > ticks)
                };
                assert_eq!(row["d"]["value"], delayed, "at {i}, {hz} Hz, {width} ms");
            }
        }
    }
}

#[tokio::test]
async fn decimal_pulse_boundaries_include_the_start_and_exclude_the_end() {
    let mut engine = library(&["test-window"]).await;
    let g = graph(
        json!([
            {"id":"p","kind":"test-window","config":{"start":1,"width":1}},
            {"id":"q","kind":"test-window","config":{"start":0.1,"width":200}}
        ]),
        &[],
    );
    let mut plan = engine.compile(&g).unwrap();
    for (port, start, end) in [("p", 1000, 1001), ("q", 100, 300)] {
        let ns = Duration::from_nanos(1);
        for (t, value) in [
            (ms(start) - ns, false),
            (ms(start), true),
            (ms(end) - ns, true),
            (ms(end), false),
        ] {
            assert_eq!(plan.run_at(t).unwrap()[port]["value"], value, "{t:?}");
        }
    }
}

#[tokio::test]
async fn a_failed_delay_input_cannot_retract_a_value_already_read_inside_the_loop() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "memory",
            r#"export default {
        delay:"ms", inputs:{n:number(),ms:input(number(),1)}, outputs:{n:number()},
        execute({inputs}) {
            if (performance.now()===1) throw Error("failed capture");
            return {n:inputs.n};
        }
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "inc",
            r#"export default {
        inputs:{n:number()}, outputs:{n:number()},
        execute:({inputs})=>({n:(inputs.n??0)+1})
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([
            {"id":"inside","kind":"inc"},{"id":"outside","kind":"inc"},{"id":"d","kind":"memory"}
        ]),
        &[
            ("d", "n", "inside", "n"),
            ("inside", "n", "d", "n"),
            ("d", "n", "outside", "n"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["inside".into(), "outside".into(), "d".into()];
    for (tick, value) in [(0, 1), (1, 2), (2, 2), (3, 3)] {
        live.refresh_at(&ids, ms(tick)).unwrap();
        assert_eq!(live.errors().contains_key("d"), tick == 1);
        assert_eq!(live.results()["inside"]["n"], value);
        assert_eq!(live.results()["outside"]["n"], value);
    }
}

#[tokio::test]
async fn simultaneous_deliveries_from_one_delay_keep_only_the_latest_sample() {
    let mut engine = library(&["delay", "counter"]).await;
    engine
        .register(
            "source",
            r#"export default {
        stateful:true, outputs:{v:boolean(), width:number()},
        execute({tick}) { return {v:tick===1, width: Math.max(1, 3-tick)}; }
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!([
            {"id":"s","kind":"source"},{"id":"d","kind":"delay"},{"id":"c","kind":"counter"}
        ]),
        &[
            ("s", "v", "d", "value"),
            ("s", "width", "d", "ms"),
            ("d", "value", "c", "count"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["d".into(), "c".into()];
    for i in 0..=3 {
        let p = live.step().unwrap();
        assert_eq!(p.tick, Some(i));
        assert_eq!(p.queued, usize::from(i < 3));
        live.refresh_at(&ids, ms(i)).unwrap();
        assert_eq!(
            live.results()["d"]["value"],
            if i < 3 { Value::Null } else { json!(false) }
        );
        assert_eq!(live.results()["c"]["value"], 0);
    }
}

#[tokio::test]
async fn a_wired_zero_delay_passes_through_even_during_off_grid_reads() {
    let mut engine = library(&["number", "clock", "delay"]).await;
    let g = graph(
        json!([
            {"id":"clock","kind":"clock"},
            {"id":"width","kind":"number"},
            {"id":"d","kind":"delay"}
        ]),
        &[
            ("clock", "value", "d", "value"),
            ("width", "value", "d", "ms"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    for (us, value) in [(39900, 0.039), (40700, 0.04), (100, 0.), (2000, 0.002)] {
        let values = plan.run_at(Duration::from_micros(us)).unwrap();
        assert_eq!(values["d"]["value"].as_f64(), Some(value));
    }
}

#[test]
fn pulse_preserves_the_waveform_and_legacy_grayscale_connections() {
    let mut g: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"p","kind":"@gemma/signals#pulse"},
            {"id":"channel","kind":"@gemma/signals#previous"},
            {"id":"gray","kind":"@gemma/signals#delay","config":{"ms":0}},
            {"id":"blue","kind":"@gemma/signals#delay","config":{"ms":0}}
        ],
        "globals":{"Gray":{"node":"p","port":"color"},"Blue":{"node":"p","port":"color.b"}},
        "bindings":{"gray":{"value":"Gray"},"blue":{"value":"Blue"}},
        "connections":[{"from":{"node":"p","port":"color.r"},"to":{"node":"channel","port":"value"}}]
    })).unwrap();
    assert_eq!(g.connections[0].from.port, "value");
    assert_eq!(
        std::mem::take(&mut g.notes),
        [
            "The name Blue is gone. A cable from p.value takes its place.",
            "The name Gray is gone. A cable from p-rgb.value takes its place."
        ]
    );
    assert_eq!(
        serde_json::from_value::<Graph>(serde_json::to_value(&g).unwrap()).unwrap(),
        g
    );
    let project = gemma::Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut engine = project.engine(&g).unwrap();
    let mut plan = engine.compile(&g).unwrap();
    let outputs = &plan.interfaces()["p"].outputs;
    assert_eq!(outputs.len(), 1);
    assert_eq!(outputs["value"], Shape::Number);
    for (t, expected) in [(0, 0.), (500, 0.5), (1000, 1.), (1500, 0.5), (2000, 0.)] {
        let sample = plan.run_at(ms(t)).unwrap();
        let value = &sample["p"]["value"];
        assert!((value.as_f64().unwrap() - expected).abs() < 1e-10);
        assert_eq!(&sample["blue"]["value"], value);
        assert_eq!(sample["gray"]["value"], json!([value, value, value]));
    }
}

#[tokio::test]
async fn a_tick_takes_over_no_preview_of_another_time_input_or_failure() {
    let mut engine = library(&["number", "relay", "delay"]).await;
    for (kind, execute) in [
        ("late", "({value: performance.now() + 1000 * inputs.x})"),
        (
            "check",
            "{if (inputs.x > 50) throw Error('too much'); return {value:inputs.x};}",
        ),
        ("sum", "({value:(previous?.outputs.value ?? 0) + inputs.x})"),
    ] {
        let source = format!(
            "export default {{ stateful: {}, inputs: {{x:number()}}, outputs: {{value:number()}},
                execute: ({{inputs, previous}}) => {execute} }}",
            kind == "sum"
        );
        engine.register(kind, source).await.unwrap();
    }
    let mut g = graph(
        json!([
            {"id":"a","kind":"number","config":{"value":1}},
            {"id":"b","kind":"number","config":{"value":5}},
            {"id":"check","kind":"check"}, {"id":"late","kind":"late"},
            {"id":"after","kind":"relay"}, {"id":"sum","kind":"sum"},
            {"id":"wait","kind":"delay","config":{"ms":2}}
        ]),
        &[
            ("a", "value", "check", "x"),
            ("check", "value", "late", "x"),
            ("late", "value", "after", "value"),
            ("check", "value", "sum", "x"),
            ("check", "value", "wait", "value"),
        ],
    );
    g.simulation_hz = 1000;
    let ids = ["check", "late", "after", "sum", "wait"].map(str::to_owned);
    let mut live = engine.live(&g).unwrap();
    let mut look = |g: &Graph, at: u64, expected: Value| {
        live.update(g).unwrap();
        assert!(live.advance_to(ms(at), 100).unwrap().reached);
        let mut values = Vec::new();
        for id in &ids {
            let port = serde_json::from_value(json!({"node":id,"port":"value"})).unwrap();
            let frame = live.present(&ids, Some(&port)).unwrap();
            values.push(serde_json::from_str::<Value>(&frame.sample.unwrap()).unwrap());
            let failed = values[0].is_null();
            assert_eq!(frame.errors.contains_key("check"), failed, "at {at} ms");
        }
        assert_eq!(json!(values), expected, "at {at} ms");
    };
    let set = |g: &mut Graph, node: usize, key: &str, value: i32| {
        g.nodes[node].config.insert(key.into(), json!(value));
    };
    look(&g, 0, json!([1, 1000, 1000, 1, null]));
    set(&mut g, 0, "value", 2);
    look(&g, 0, json!([2, 2000, 2000, 1, null]));
    look(&g, 1, json!([2, 2001, 2001, 3, null]));
    look(&g, 2, json!([2, 2002, 2002, 5, 1]));
    look(&g, 3, json!([2, 2003, 2003, 7, 2]));
    g.connections[0].from.node = "b".into();
    look(&g, 3, json!([5, 5003, 5003, 7, 2]));
    g.connections[0].from.node = "a".into();
    look(&g, 4, json!([2, 2004, 2004, 9, 2]));
    set(&mut g, 0, "value", 99);
    look(&g, 4, json!([null, 4, 4, 9, 2]));
    set(&mut g, 0, "value", 3);
    look(&g, 5, json!([3, 3005, 3005, 12, 2]));
    set(&mut g, 0, "value", 99);
    look(&g, 5, json!([null, 5, 5, 12, 2]));
    look(&g, 6, json!([null, 6, 6, 12, 2]));
    set(&mut g, 0, "value", 4);
    look(&g, 6, json!([4, 4006, 4006, 12, 2]));
    look(&g, 7, json!([4, 4007, 4007, 16, 3]));
    set(&mut g, 6, "ms", 0);
    look(&g, 7, json!([4, 4007, 4007, 16, 4]));
    set(&mut g, 6, "ms", 2);
    set(&mut g, 0, "value", 6);
    look(&g, 7, json!([6, 6007, 6007, 16, 3]));
}
