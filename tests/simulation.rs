use crate::common::library_node;
use crate::shown::look;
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
            ("d", "value", "repeat", "list"),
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
            ("a", "selected", "d", "value"),
            ("d", "value", "a", "case2"),
        ],
    );
    assert!(matches!(
        engine.check(&choice).unwrap()["a"].outputs["selected"],
        Shape::Union { .. }
    ));
}

use std::{sync::Arc, time::Duration};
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
        json!([{"id":"n","kind":"increment"},{"id":"d","kind":"delay","config":{"delay":1e-05}}]),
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
async fn a_graph_whose_nodes_all_rest_sleeps_until_an_edit() {
    let mut engine = library(&["delay", "previous"]).await;
    for (kind, source) in [
        ("limit", "export default { config: { top: 5 }, inputs: { x: number() }, outputs: { y: number() },
            execute: ({ config: { top }, inputs: { x } }) => ({ y: Math.min((x ?? 0) + 1, top) }) }"),
        ("ticks", "export default { stateful: true, inputs: { x: number() }, outputs: { at: number() },
            execute({ tick, rest }) { rest(); return { at: tick }; } }"),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let mut g = graph(
        json!([{"id":"limit","kind":"limit"}, {"id":"delay","kind":"delay","config":{"delay":0.001}},
            {"id":"previous","kind":"previous"}, {"id":"ticks","kind":"ticks"}]),
        &[
            ("limit", "y", "delay", "value"),
            ("delay", "value", "limit", "x"),
            ("limit", "y", "previous", "value"),
            ("previous", "previous", "ticks", "x"),
        ],
    );
    let ids = ["limit", "previous", "ticks"].map(String::from);
    let mut live = engine.live(&g).unwrap();
    let settle = |live: &mut gemma::LiveGraph, from: u64| {
        let ticks =
            (from..from + 50).take_while(|&at| live.advance_to(ms(at), 1).unwrap().next.is_some());
        let last = from + ticks.count() as u64;
        live.refresh_at(&ids, ms(last)).unwrap();
        let results = live.results();
        let seen = ["limit", "previous", "ticks"]
            .map(|id| results[id].values().next().unwrap().as_u64().unwrap());
        assert!(last < from + 50);
        (last, seen)
    };
    let (asleep, seen) = settle(&mut live, 0);
    assert_eq!(seen, [5, 4, 4]);
    assert!(asleep < 10);
    g.nodes[0].config.insert("top".into(), json!(7));
    live.update(&g).unwrap();
    let p = live.sleep_to(ms(1000)).unwrap();
    assert_eq!((p.tick, p.steps, p.next), (Some(1000), 0, Some(1.001)));
    let (_, seen) = settle(&mut live, 1001);
    assert_eq!(seen, [7, 6, 1002]);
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
        json!([{"id":"n","kind":"add"},{"id":"d","kind":"delay","config":{"delay":0}},
               {"id":"width","kind":"number","config":{"value":1}}]),
        &[("n", "y", "d", "value"), ("d", "value", "n", "x")],
    );
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::InstantFeedback(_)))
    ));
    g.nodes[1].config.insert("delay".into(), json!(0.001));
    engine.check(&g).unwrap();
    for (a, output, b, input) in [("width", "value", "d", "delay"), ("n", "y", "n", "other")] {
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
            ("and", "result", "sink", "value"),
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
            {"id":"and","kind":"logic"}, {"id":"wait","kind":"delay","config":{"delay":0.01}},
            {"id":"c","kind":"counter"},{"id":"time","kind":"sample"},
            {"id":"clock","kind":"clock"}
        ]),
        &[
            ("a", "value", "and", "a"),
            ("b", "value", "and", "b"),
            ("and", "result", "wait", "value"),
            ("wait", "value", "c", "signal"),
            ("wait", "value", "time", "trigger"),
            ("clock", "elapsed", "time", "value"),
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
    assert_eq!(observed["c"]["total"], 1);
    assert_eq!(observed["time"]["stored"], 0.0115);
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
    assert_eq!(live.results()["time"]["stored"], 0.0115);
    assert_eq!(live.results()["c"]["total"], 1);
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
            {"id":"delay","kind":"delay","config":{"delay":0.01}}
        ]),
        &[
            ("seed", "value", "initial", "case1"),
            ("delay", "value", "initial", "case0"),
            ("initial", "selected", "plus", "n"),
            ("plus", "v", "delay", "value"),
        ],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        let start = plan.run_at(ms(0)).unwrap();
        assert_eq!(start["initial"]["selected"], 10);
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
async fn an_alarm_rings_after_its_time_and_repeats_while_start_is_held() {
    let engine = library(&["alarm"]).await;
    let config = json!({"duration":0.005,"ringDuration":0.002,"startPressed":true});
    let mut g = graph(json!([{"id":"a","kind":"alarm","config":config}]), &[]);
    let mut live = engine.live(&g).unwrap();
    let mut rings = |g: &Graph, at| {
        live.update(g).unwrap();
        live.refresh_at(&["a".into()], ms(at)).unwrap();
        live.results()["a"]["ringing"] == true
    };
    let held = [0, 4, 5, 6, 7, 10].map(|at| rings(&g, at));
    assert_eq!(held, [false, false, true, true, false, true]);
    g.nodes[0]
        .config
        .insert("startPressed".into(), false.into());
    assert_eq!(
        [12, 15, 17, 20].map(|at| rings(&g, at)),
        [false, true, false, false]
    );
}

#[tokio::test]
async fn an_alarm_that_was_due_in_a_leap_rings_once() {
    let engine = library(&["alarm"]).await;
    let config = json!({"duration":0.005,"ringDuration":0.002,"startPressed":true});
    let g = graph(json!([{"id":"a","kind":"alarm","config":config}]), &[]);
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(3), 10).unwrap();
    live.leap_to(ms(100)).unwrap();
    let rings = [100, 101, 102, 104, 105].map(|at| {
        live.refresh_at(&["a".into()], ms(at)).unwrap();
        live.results()["a"]["ringing"] == true
    });
    assert_eq!(rings, [true, true, false, false, true]);
}

#[tokio::test]
async fn a_leap_is_one_long_tick_that_brings_what_was_on_its_way() {
    let mut engine = library(&["delay"]).await;
    let source = "export default {
        outputs: { n: number(), pulse: boolean(), delays: array(number()) },
        execute() {
            const n = Math.round(performance.now());
            return { n, pulse: n === 3, delays: [0.01, 0.005] };
        }
    }";
    let memory = "export default {
        stateful: true, outputs: { delta: number(), runs: number() },
        execute: ({ delta, previous }) => ({ delta, runs: (previous?.outputs.runs ?? 0) + 1 })
    }";
    engine.register("source", source).await.unwrap();
    engine.register("memory", memory).await.unwrap();
    let late = |id: &str| json!({"id":id,"kind":"delay","config":{"delay":0.01}});
    let g = graph(
        json!([{"id":"s","kind":"source"},{"id":"m","kind":"memory"},late("n"),late("pulse"),late("list")]),
        &[
            ("s", "n", "n", "value"),
            ("s", "pulse", "pulse", "value"),
            ("s", "pulse", "list", "value"),
            ("s", "delays", "list", "delay"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(5), 10).unwrap();
    let progress = live.leap_to(ms(500)).unwrap();
    assert_eq!((progress.tick, progress.steps), (Some(500), 1));
    let ids = ["m", "n", "pulse", "list"].map(String::from);
    for (at, n, pulse) in [(500, 5, true), (501, 5, false), (510, 500, false)] {
        live.refresh_at(&ids, ms(at)).unwrap();
        let results = live.results();
        assert_eq!(results["n"]["value"], n);
        assert_eq!(results["pulse"]["value"], pulse);
        assert_eq!(results["list"]["value"], json!([pulse, pulse]));
        assert_eq!(results["m"]["runs"], at - 500 + 7);
        assert_eq!(results["m"]["delta"], if at == 500 { 0.495 } else { 0.001 });
    }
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
    let engine = library(&["toggle", "delay", "logic", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"before","kind":"toggle","config":{"on":true}},
            {"id":"after","kind":"toggle","config":{"on":true}},
            {"id":"delayed","kind":"delay","config":{"delay":0.01}},
            {"id":"and","kind":"logic"},
            {"id":"counter","kind":"counter"}
        ]),
        &[
            ("before", "on", "and", "a"),
            ("after", "on", "delayed", "value"),
            ("delayed", "value", "and", "b"),
            ("and", "result", "counter", "signal"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let p = live.advance_to(ms(9), 10).unwrap();
    assert!(p.reached);
    assert_eq!(p.steps, 10);
    assert_eq!(p.time, 0.009);
    assert_eq!(p.next, Some(0.01));
    assert_eq!(p.queued, 1);
    g.nodes[0].config.insert("on".into(), json!(false));
    live.update(&g).unwrap();
    let p = live.advance_to(ms(10), 1).unwrap();
    assert_eq!(p.queued, 0);
    assert_eq!(p.steps, 1);
    let ids = ["counter", "and", "delayed"].map(str::to_owned);
    live.refresh_at(&ids, ms(10)).unwrap();
    assert_eq!(live.results()["delayed"]["value"], true);
    assert_eq!(live.results()["and"]["result"], false);
    assert_eq!(live.results()["counter"]["total"], 0);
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
    let before = live
        .advance_to(Duration::from_secs_f64(1. / 120.), 1)
        .unwrap();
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
    let p = live.advance_to(Duration::ZERO, 10).unwrap();
    assert_eq!(p.next, Some(1. / 120.));
    g.nodes[0].kind = "missing".into();
    assert!(live.update(&g).is_err());
    assert_eq!(live.advance_to(tick, 1).unwrap().steps, 1);
    let ids = ["c".into()];
    for _ in 0..3 {
        assert_eq!(live.advance_to(tick, 1).unwrap().steps, 0);
        look(&mut live, &ids, None);
        live.refresh_at(&ids, tick).unwrap();
        assert_eq!(live.results()["c"]["sample"], 2);
        assert_eq!(live.results()["c"]["t"], 1000. / 120.);
    }
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert_eq!(live.results()["c"]["sample"], 121);
}

#[tokio::test]
async fn a_delay_without_room_says_so_and_time_goes_on() {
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
            {"id":"wait","kind":"delay","config":{"delay":1}}
        ]),
        &[("source", "n", "wait", "value")],
    );
    g.simulation_hz = 1_000_000;
    let mut live = engine.live(&g).unwrap();
    let p = live.advance_to(ms(1), 2000).unwrap();
    assert_eq!(p.queued, 1001);
    assert!(live.advance_to(ms(66), 70000).unwrap().reached);
    live.refresh_at(&["wait".into()], ms(66)).unwrap();
    assert_eq!(live.errors().keys().collect::<Vec<_>>(), ["wait"]);
    live.reset().unwrap();
    let initial = live.advance_to(ms(0), 1).unwrap();
    assert_eq!(initial.queued, 1);
    assert_eq!(initial.next, Some(0.000001));
}

#[tokio::test]
async fn retrying_a_failed_batch_preserves_deliveries_and_history() {
    let mut engine = library(&["delay"]).await;
    engine
        .register(
            "sequence",
            r#"export default {
        stateful:true, outputs:{value:number(),wait:number()},
        execute({tick}) {
            const n = Math.min(tick, 1023);
            return {value:n,wait:0.005};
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
            if (tick !== 5000+n || inputs.v !== n)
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
            ("source", "wait", "wait", "delay"),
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
            {"id":"wait","kind":"delay","config":{"delay":0.01}},
            {"id":"count","kind":"counter"}
        ]),
        &[
            ("button", "pressed", "wait", "value"),
            ("wait", "value", "count", "signal"),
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
    assert_eq!(live.results()["count"]["total"], 0);
    assert_eq!(live.results()["wait"]["value"], false);
}

#[tokio::test]
async fn independent_edges_that_arrive_together_through_delays_are_atomic() {
    let mut engine = library(&["test-window", "delay", "logic", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"a","kind":"test-window","config":{"start":0,"width":1}},
            {"id":"b","kind":"test-window","config":{"start":0.002,"width":1}},
            {"id":"left","kind":"delay","config":{"delay":0.002}},
            {"id":"right","kind":"delay","config":{"delay":0.001}},
            {"id":"and","kind":"logic"},
            {"id":"count","kind":"counter"}
        ]),
        &[
            ("a", "value", "left", "value"),
            ("b", "value", "right", "value"),
            ("left", "value", "and", "a"),
            ("right", "value", "and", "b"),
            ("and", "result", "count", "signal"),
        ],
    );
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        assert_eq!(plan.run_at(ms(2)).unwrap()["left"]["value"], true);
        let values = plan.run_at(ms(3)).unwrap();
        assert_eq!(values["left"]["value"], false);
        assert_eq!(values["right"]["value"], true);
        assert_eq!(values["count"]["total"], 0);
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
           {"id":"wait","kind":"delay","config":{"delay":0.01}}
        ]),
        &[("n", "value", "wait", "value")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["wait".to_owned()];
    for i in 0..3 {
        if i > 0 {
            live.advance_to(ms(i - 1), 20).unwrap();
        }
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
      delay:"wait",inputs:{n:number(),wait:input(number(),0.001)},outputs:{n:number()},execute:({inputs})=>({n:inputs.n ?? 9})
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
async fn a_loop_needs_a_delay_and_an_output_that_fits() {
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
            {"id":"d","kind":"delay","config":{"delay":0.001}}
          ],
          "connections":[
            {"from":{"node":"f","port":"y"},"to":{"node":"d","port":"value"}},
            {"from":{"node":node,"port":port},"to":{"node":"f","port":"x"}}
          ]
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
        json!([
            {"id":"a","kind":"pass"},
            {"id":"b","kind":"pass"},
            {"id":"d","kind":"delay","config":{"delay":0.001}},
            {"id":"e","kind":"pass"}
        ]),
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

    let mut last = live.interfaces().clone();
    for (node, key, value, asked) in [
        (3, "x", 7., &["e"][..]),
        (2, "delay", 0.002, &["a", "b", "d"]),
        (3, "x", 8., &["e"]),
    ] {
        g.nodes[node].config.insert(key.into(), json!(value));
        live.update(&g).unwrap();
        let old = std::mem::replace(&mut last, live.interfaces().clone());
        let new = last
            .iter()
            .filter(|(id, spec)| !Arc::ptr_eq(&old[*id], spec));
        assert_eq!(new.map(|(id, _)| id).collect::<Vec<_>>(), asked);
    }
    live.refresh_at(&["b".into(), "e".into()], ms(9)).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["e"]["y"], 8);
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
async fn a_loop_starts_from_a_seed_of_another_size() {
    let mut engine = library(&["delay"]).await;
    for (kind, source) in [
        (
            "seed",
            "outputs: { y: texture() }, execute: () => ({ y: createTexture({ width: 2, height: 1 }, new Uint8Array(8)) })",
        ),
        (
            "either",
            "inputs: { a: any(), b: any() }, outputs: ({ shapes }) => ({ y: union(shapes.a, shapes.b) }),
            execute: ({ inputs: { a, b } }) => ({ y: a ?? b })",
        ),
        (
            "wider",
            "inputs: { x: texture() }, outputs: { y: texture() },
            execute({ inputs: { x } }) {
                const width = x.texture.width + 1;
                return { y: createTexture({ width, height: 1 }, new Uint8Array(4 * width)) };
            }",
        ),
    ] {
        let source = format!("export default {{ {source} }}");
        engine.register(kind, source).await.unwrap();
    }
    let g = graph(
        json!([{"id":"seed","kind":"seed"}, {"id":"either","kind":"either"}, {"id":"wider","kind":"wider"},
            {"id":"back","kind":"delay","config":{"delay":0.001}}]),
        &[
            ("back", "value", "either", "a"),
            ("seed", "y", "either", "b"),
            ("either", "y", "wider", "x"),
            ("wider", "y", "back", "value"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    for width in 3..6 {
        let results = plan.run_at(ms(width - 3)).unwrap();
        assert_eq!(results["wider"]["y"]["texture"]["width"], width);
    }
}

#[tokio::test]
async fn a_sub_tick_window_opens_only_if_a_tick_lands_in_it() {
    let mut engine = library(&["test-window", "counter"]).await;
    let mut g = graph(
        json!([
            {"id":"pulse","kind":"test-window","config":{"start":0.000005,"width":0.003}},
            {"id":"count","kind":"counter"}
        ]),
        &[("pulse", "value", "count", "signal")],
    );
    for (hz, seen) in [(1000, false), (1_000_000, true)] {
        g.simulation_hz = hz;
        let mut plan = engine.compile(&g).unwrap();
        for us in [4, 5, 6, 7, 8, 1000, 6] {
            let sample = plan.run_at(Duration::from_micros(us)).unwrap();
            assert_eq!(sample["pulse"]["value"], seen && (5..8).contains(&us));
            assert_eq!(sample["count"]["total"], i32::from(seen && us >= 5));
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
        &[("window", "value", "c", "signal")],
    );
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&["n".into()], ms(100)).unwrap();
    assert_eq!(live.results().len(), 1);
    live.refresh_at(&["c".into()], ms(100)).unwrap();
    assert_eq!(live.results()["c"]["total"], 1);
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
            if (time > 0 && config.blocked) while (true) Bun.sleepSync(1);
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
    let report = look(&mut live, &ids, None);
    assert!(
        report
            .errors
            .get("s")
            .is_some_and(|error| error.contains("took longer")),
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
            {"id":"transport","kind":"delay","config":{"delay":0.002}},
            {"id":"kick","kind":"compare","config":{"op":"<"}},
            {"id":"exact","kind":"alarm","config":{"duration":0.039,"ringDuration":0.002}},
            {"id":"edges","kind":"counter"},
            {"id":"rise","kind":"sample"}
        ]),
        &[
            ("clock", "elapsed", "a", "a"),
            ("clock", "elapsed", "b", "a"),
            ("from", "value", "a", "b"),
            ("to", "value", "b", "b"),
            ("a", "result", "signal", "a"),
            ("b", "result", "signal", "b"),
            ("signal", "result", "n", "signal"),
            ("signal", "result", "capture", "trigger"),
            ("clock", "elapsed", "capture", "value"),
            ("clock", "elapsed", "previous", "value"),
            ("clock", "elapsed", "transport", "value"),
            ("clock", "elapsed", "kick", "a"),
            ("from", "value", "kick", "b"),
            ("kick", "result", "exact", "start"),
            ("exact", "ringing", "edges", "signal"),
            ("exact", "ringing", "rise", "trigger"),
            ("clock", "elapsed", "rise", "value"),
        ],
    )
}

async fn window_engine() -> Engine {
    library(&[
        "number", "clock", "sample", "compare", "logic", "counter", "previous", "delay", "alarm",
        "toggle", "switch",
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
    assert_eq!(reference["n"]["total"], 1);
    for (num, den) in [(24, 1), (25, 1), (30, 1), (60, 1), (30000, 1001), (240, 1)] {
        let mut plan = engine.compile(&g).unwrap();
        for i in 0..=num / den {
            let t = Duration::from_secs_f64(f64::from(i * den) / f64::from(num));
            let sample = plan.run_at(t).unwrap();
            if t == ms(40) {
                assert_eq!(sample["signal"]["result"], true);
                assert_eq!(sample["clock"]["elapsed"], 0.04);
                assert_eq!(sample["previous"]["previous"], 0.039);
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
    assert_eq!(sample["signal"]["result"], true);
    assert_eq!(sample["exact"]["ringing"], true);
    assert_eq!(sample["n"]["total"], 1);
    assert_eq!(sample["clock"]["elapsed"], 0.04);
    assert_eq!(sample["capture"]["stored"], 0.039);
    assert_eq!(sample["edges"]["total"], 1);
    assert_eq!(sample["rise"]["stored"], 0.039);
    assert_eq!(sample["transport"]["value"], 0.038);
    let end = plan.run_at(ms(1000)).unwrap();
    assert_eq!(end["n"]["total"], 1);
    assert_eq!(end["previous"]["previous"], 0.999);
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
        &[("t", "elapsed", "draw", "x")],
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
            "from":{"node":"t","port":"elapsed"},"to":{"node":"history","port":"value"}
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
    assert_eq!(end["history"]["previous"], 0.041);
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
        display:({output}) => [ui.field(gp.text(output("time")))]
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
    assert_eq!(shown["signal"]["result"], true);
    assert_eq!(
        shown["probe"],
        serde_json::from_value::<gemma::Values>(
            json!({"time":0.04,"frame":40,"delta":0.001,"samples":41})
        )
        .unwrap()
    );
    let endpoint = serde_json::from_value(json!({"node":"clock","port":"elapsed"})).unwrap();
    for _ in 0..4 {
        live.refresh_at(&ids, ms(40)).unwrap();
        assert_eq!(live.results(), &shown);
        let view = look(&mut live, &ids, Some(&endpoint));
        assert_eq!(view.sample.as_deref(), Some("0.04"));
        assert_eq!(view.displays["probe"]["widgets"][0]["root"]["text"], "0.04");
    }
    let w = g.nodes.iter_mut().find(|n| n.id == "exact").unwrap();
    w.config.insert("ringDuration".into(), json!(0.0025));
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
            ("button", "pressed", "clock", "pressed"),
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
    let g = graph(
        json!([
        {"id":"time","kind":"@gemma/motion#clock"},
        {"id":"clock","kind":"relay"},
        {"id":"scale","kind":"scale"},
        {"id":"zero","kind":"delay","config":{"delay":0}},
        {"id":"late","kind":"delay","config":{"delay":0.002}},
        {"id":"window","kind":"test-window","config":{"start":0.039,"width":2}},
        {"id":"unrelated","kind":"test-window","config":{"start":0.0395,"width":0.25}},
        {"id":"direct","kind":"sample"},{"id":"via","kind":"sample"},
        {"id":"alias","kind":"sample"},{"id":"h","kind":"hold"},
        {"id":"before","kind":"previous"},{"id":"n","kind":"counter"},
        {"id":"bit","kind":"sample"},{"id":"delayed","kind":"sample"}
        ]),
        &[
            ("time", "elapsed", "clock", "value"),
            ("time", "elapsed", "direct", "value"),
            ("window", "value", "direct", "trigger"),
            ("window", "value", "via", "trigger"),
            ("scale", "v", "alias", "value"),
            ("window", "value", "alias", "trigger"),
            ("window", "value", "bit", "trigger"),
            ("scale", "v", "h", "value"),
            ("window", "value", "h", "open"),
            ("window", "value", "delayed", "trigger"),
            ("clock", "value", "scale", "x"),
            ("clock", "value", "zero", "value"),
            ("zero", "value", "via", "value"),
            ("clock", "value", "late", "value"),
            ("late", "value", "delayed", "value"),
            ("scale", "brief", "bit", "value"),
            ("scale", "brief", "n", "signal"),
            ("scale", "v", "before", "value"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    for t in [100, 40, 39, 40, 41, 100] {
        let values = plan.run_at(ms(t)).unwrap();
        assert_eq!(values["direct"]["stored"], 0.039);
        assert_eq!(values["via"]["stored"], 0.039);
        assert_eq!(values["alias"]["stored"], 0.078);
        assert_eq!(values["h"]["value"], if t == 39 { 0.078 } else { 0.08 });
        assert_eq!(values["bit"]["stored"], true);
        assert_eq!(values["n"]["total"], 1);
        assert_eq!(values["delayed"]["stored"], 0.037);
        if t == 40 {
            assert_eq!(values["before"]["previous"], 0.078);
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
    assert_eq!(
        look(&mut live, &ids, None).displays["result"]["driven"]["x"],
        78
    );
    assert_eq!(live.results()["result"]["x"], 78);
    assert_eq!(live.results()["result"]["y"], 78);
    live.refresh_at(&ids, ms(60)).unwrap();
    assert_eq!(live.results()["result"]["x"], 80);
    assert_eq!(live.results()["result"]["y"], 80);
}

#[tokio::test]
async fn the_rate_round_trips_and_only_a_successful_rate_change_resets_history() {
    let engine = library(&["number", "relay", "delay"]).await;
    let mut g: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"n","kind":"number","config":{"value":1}},
                 {"id":"d","kind":"delay","config":{"delay":0.002}}],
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
        look(&mut live, &ids, None);
        look(&mut live, &ids, None);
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
    look(&mut live, &ids, None);
    assert_eq!(live.step().unwrap().tick, Some(0));
    live.refresh_at(&ids, ms(10)).unwrap();
    for _ in 0..4 {
        look(&mut live, &ids, None);
        look(&mut live, &ids, None);
    }
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["a"]["sum"], 2);
    assert_eq!(live.results()["a"]["n"], 1);
}

#[tokio::test]
async fn a_failed_delay_input_cannot_retract_a_value_already_read_inside_the_loop() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "memory",
            r#"export default {
        delay:"wait", inputs:{n:number(),wait:input(number(),0.001)}, outputs:{n:number()},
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
        execute({tick}) { return {v:tick===1, width: Math.max(1, 3-tick) / 1000}; }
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
            ("s", "width", "d", "delay"),
            ("d", "value", "c", "signal"),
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
        assert_eq!(live.results()["c"]["total"], 0);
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
            ("clock", "elapsed", "d", "value"),
            ("width", "value", "d", "delay"),
        ],
    );
    let mut plan = engine.compile(&g).unwrap();
    for (us, value) in [(39900, 0.039), (40700, 0.04), (100, 0.), (2000, 0.002)] {
        let values = plan.run_at(Duration::from_micros(us)).unwrap();
        assert_eq!(values["d"]["value"].as_f64(), Some(value));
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
            {"id":"wait","kind":"delay","config":{"delay":0.002}}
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
            let frame = look(&mut live, &ids, Some(&port));
            values.push(serde_json::from_str::<Value>(&frame.sample.unwrap()).unwrap());
            let failed = values[0].is_null();
            assert_eq!(frame.errors.contains_key("check"), failed, "at {at} ms");
        }
        assert_eq!(json!(values), expected, "at {at} ms");
    };
    let set = |g: &mut Graph, node: usize, key: &str, value: Value| {
        g.nodes[node].config.insert(key.into(), value);
    };
    look(&g, 0, json!([1, 1000, 1000, 1, null]));
    set(&mut g, 0, "value", json!(2));
    look(&g, 0, json!([2, 2000, 2000, 1, null]));
    look(&g, 1, json!([2, 2001, 2001, 3, null]));
    look(&g, 2, json!([2, 2002, 2002, 5, 1]));
    look(&g, 3, json!([2, 2003, 2003, 7, 2]));
    g.connections[0].from.node = "b".into();
    look(&g, 3, json!([5, 5003, 5003, 7, 2]));
    g.connections[0].from.node = "a".into();
    look(&g, 4, json!([2, 2004, 2004, 9, 2]));
    set(&mut g, 0, "value", json!(99));
    look(&g, 4, json!([null, 4, 4, 9, 2]));
    set(&mut g, 0, "value", json!(3));
    look(&g, 5, json!([3, 3005, 3005, 12, 2]));
    set(&mut g, 0, "value", json!(99));
    look(&g, 5, json!([null, 5, 5, 12, 2]));
    look(&g, 6, json!([null, 6, 6, 12, 2]));
    set(&mut g, 0, "value", json!(4));
    look(&g, 6, json!([4, 4006, 4006, 12, 2]));
    look(&g, 7, json!([4, 4007, 4007, 16, 3]));
    set(&mut g, 6, "delay", json!(0));
    look(&g, 7, json!([4, 4007, 4007, 16, 4]));
    set(&mut g, 6, "delay", json!(0.002));
    set(&mut g, 0, "value", json!(6));
    look(&g, 7, json!([6, 6007, 6007, 16, 3]));
}
