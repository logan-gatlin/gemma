mod common;
use common::library_node;
use gemma::{Engine, Graph, LiveGraph, Values};
use serde_json::{Value, json};
use std::time::Duration;

async fn bench(others: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    engine
        .register("progress", library_node("progress"))
        .await
        .unwrap();
    for name in others {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn reading(values: &Values) -> f64 {
    values["progress"].as_f64().unwrap()
}

#[tokio::test]
async fn only_the_three_controls_take_cables_and_the_bar_has_one_output() {
    let mut engine = bench(&[]).await;
    let older = values(json!({"mode": "hold", "reverse": false}));
    let interface = engine.resolve("progress", &older).unwrap();
    assert_eq!(interface.inputs.len(), 3);
    for port in ["duration", "start", "reset"] {
        assert!(interface.inputs.contains_key(port));
    }
    assert_eq!(interface.outputs.len(), 1);
    assert!(interface.outputs.contains_key("progress"));
    let idle = engine.execute("progress", &older, &Values::new()).unwrap();
    assert_eq!(idle, values(json!({"progress":0})));
    let missing = values(json!({"duration": null}));
    let result = engine
        .execute("progress", &Values::new(), &missing)
        .unwrap();
    assert_eq!(result["progress"], Value::Null);
}

#[tokio::test]
async fn a_duration_must_be_positive() {
    let mut engine = bench(&[]).await;
    for duration in [0., -100.] {
        let saved = values(json!({ "duration": duration }));
        assert!(engine.resolve("progress", &saved).is_err());
        let error = engine
            .execute("progress", &Values::new(), &saved)
            .unwrap_err()
            .to_string();
        assert!(error.contains("Duration must be positive"), "{error}");
    }
}

fn graph(hz: u32, nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|&(a, out, b, input)| {
            json!({"from": {"node": a, "port": out}, "to": {"node": b, "port": input}})
        })
        .collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": wires, "simulation_hz": hz}))
        .unwrap()
}

fn playing(held: bool) -> Graph {
    let op = if held { "≥" } else { "=" };
    graph(
        60,
        json!([
            {"id":"clock","kind":"clock"},
            {"id":"zero","kind":"number","config":{"value":0}},
            {"id":"on","kind":"compare","config":{"op":op}},
            {"id":"go","kind":"delay","config":{"ms":200}},
            {"id":"p","kind":"progress","config":{"duration":450}}
        ]),
        &[
            ("clock", "value", "on", "a"),
            ("zero", "value", "on", "b"),
            ("on", "value", "go", "value"),
            ("go", "value", "p", "start"),
        ],
    )
}

fn during(tick: u32) -> Duration {
    Duration::from_secs_f64((f64::from(tick) + 0.5) / 60.)
}

fn show(live: &mut LiveGraph, tick: u32) -> f64 {
    live.refresh_at(&["p".into()], during(tick)).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    reading(&live.results()["p"])
}

#[tokio::test]
async fn a_seek_in_either_direction_gives_the_same_reading_as_playback() {
    for looping in [false, true] {
        let g = playing(looping);
        let mut engine = bench(&["clock", "number", "compare", "delay"]).await;
        let played: Vec<_> = {
            let mut plan = engine.compile(&g).unwrap();
            (0..120)
                .map(|_| reading(&plan.run().unwrap()["p"]))
                .collect()
        };
        assert_eq!(played[12], 0.);
        assert!(played[13] > 0.);
        assert_eq!(played[39], if looping { 0. } else { 1. });
        let mut plan = engine.compile(&g).unwrap();
        for tick in [90, 3, 39, 38, 40, 40, 119, 0, 12, 11, 66, 65, 119] {
            let found = plan.run_at(during(tick)).unwrap();
            assert_eq!(
                reading(&found["p"]),
                played[tick as usize],
                "loop={looping} on tick {tick}"
            );
        }
        drop(plan);
        let mut live = engine.live(&g).unwrap();
        for tick in [100, 30, 31, 11] {
            live.reset().unwrap();
            assert_eq!(show(&mut live, tick), played[tick as usize]);
        }
    }
}

#[tokio::test]
async fn buttons_and_cables_retrigger_reset_and_drive_keyframes() {
    let engine = bench(&["button", "keyframes", "boolean"]).await;
    let mut g = graph(
        1000,
        json!([
            {"id":"go","kind":"button"},
            {"id":"stop","kind":"boolean"},
            {"id":"p","kind":"progress","config":{"duration":100}},
            {"id":"keys","kind":"keyframes","config":{"keys":[
                {"at":0,"value":-0.5,"shape":"linear"},{"at":1,"value":1.5,"shape":"linear"}
            ]}}
        ]),
        &[
            ("go", "value", "p", "start"),
            ("stop", "value", "p", "reset"),
            ("p", "progress", "keys", "position"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    let mut check = |at, graph: &Graph, progress: f64| {
        live.update(graph).unwrap();
        live.refresh_at(&["p".into(), "keys".into()], Duration::from_millis(at))
            .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let result = live.results();
        assert_eq!(reading(&result["p"]), progress, "at {at}");
        assert_eq!(
            result["keys"]["value"].as_f64().unwrap(),
            progress * 2. - 0.5
        );
    };
    check(500, &g, 0.);
    g.nodes[0].config.insert("pressed".into(), true.into());
    check(501, &g, 0.);
    check(551, &g, 0.5);
    check(601, &g, 0.);
    check(650, &g, 0.49);
    g.nodes[2].config.insert("startPressed".into(), true.into());
    check(651, &g, 0.);
    g.nodes[2]
        .config
        .insert("startPressed".into(), false.into());
    g.nodes[0].config.insert("pressed".into(), false.into());
    check(676, &g, 0.25);
    g.nodes[0].config.insert("pressed".into(), true.into());
    check(677, &g, 0.);
    check(727, &g, 0.5);
    g.nodes[1].config.insert("value".into(), true.into());
    check(728, &g, 0.);
    g.nodes[1].config.insert("value".into(), false.into());
    check(729, &g, 0.);
    g.nodes[2].config.insert("startPressed".into(), true.into());
    g.nodes[2].config.insert("resetPressed".into(), true.into());
    check(730, &g, 0.);
    g.nodes[2]
        .config
        .insert("resetPressed".into(), false.into());
    g.nodes[2]
        .config
        .insert("startPressed".into(), false.into());
    check(731, &g, 0.);
    g.nodes[2].config.insert("startPressed".into(), true.into());
    check(732, &g, 0.);
    check(757, &g, 0.25);
    check(832, &g, 0.);
    check(857, &g, 0.25);
    g.nodes[2].config.insert("resetPressed".into(), true.into());
    check(858, &g, 0.);
    check(883, &g, 0.);
}

fn check_at(live: &mut LiveGraph, graph: &Graph, at: u64, expected: f64) {
    live.update(graph).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(at))
        .unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(reading(&live.results()["p"]), expected, "at {at}");
}

#[tokio::test]
async fn unplugging_reset_starts_the_run_if_the_switch_still_drives_start() {
    let engine = bench(&["boolean"]).await;
    let mut g = graph(
        1000,
        json!([
            {"id":"switch","kind":"boolean","config":{"value":true}},
            {"id":"p","kind":"progress"}
        ]),
        &[
            ("switch", "value", "p", "start"),
            ("switch", "value", "p", "reset"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    check_at(&mut live, &g, 350, 0.);
    let reset = g.connections.pop().unwrap();
    check_at(&mut live, &g, 351, 0.);
    check_at(&mut live, &g, 851, 0.5);
    check_at(&mut live, &g, 1601, 0.25);
    g.connections.push(reset);
    check_at(&mut live, &g, 1602, 0.);
    g.nodes[0].config.insert("value".into(), false.into());
    check_at(&mut live, &g, 1852, 0.);
}

#[tokio::test]
async fn held_start_repeats_until_release_then_finishes_the_current_pass() {
    for cable in [false, true] {
        let engine = bench(&["boolean"]).await;
        let mut g = graph(
            1000,
            json!([
                {"id":"go","kind":"boolean"},
                {"id":"p","kind":"progress","config":{"duration":100}}
            ]),
            &[("go", "value", "p", "start")],
        );
        let (source, key) = if cable {
            (0, "value")
        } else {
            (1, "startPressed")
        };
        g.nodes[source].config.insert(key.into(), true.into());
        let mut live = engine.live(&g).unwrap();
        check_at(&mut live, &g, 0, 0.);
        check_at(&mut live, &g, 99, 0.99);
        check_at(&mut live, &g, 100, 0.);
        check_at(&mut live, &g, 225, 0.25);
        g.nodes[source].config.insert(key.into(), false.into());
        check_at(&mut live, &g, 226, 0.26);
        check_at(&mut live, &g, 299, 0.99);
        check_at(&mut live, &g, 300, 1.);
        check_at(&mut live, &g, 475, 1.);
        g.nodes[source].config.insert(key.into(), true.into());
        check_at(&mut live, &g, 476, 0.);
        check_at(&mut live, &g, 601, 0.25);
    }
}
