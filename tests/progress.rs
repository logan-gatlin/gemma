use crate::common::library_node;
use gemma::{Engine, Graph, LiveGraph};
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

fn check_at(live: &mut LiveGraph, graph: &Graph, at: u64, expected: f64) {
    live.update(graph).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(at))
        .unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["p"]["progress"], expected, "at {at}");
}

#[tokio::test]
async fn held_start_repeats_until_release_then_finishes_the_current_pass() {
    for cable in [false, true] {
        let engine = bench(&["fixed"]).await;
        let mut g = graph(
            1000,
            json!([
                {"id":"go","kind":"fixed","config":{"value":false}},
                {"id":"p","kind":"progress","config":{"duration":0.1}}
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
