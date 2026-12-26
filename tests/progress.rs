use crate::common::{every_ms, node_path};
use gemma::{Engine, Graph, LiveGraph};
use serde_json::json;
use std::time::Duration;

fn check_at(live: &mut LiveGraph, graph: &Graph, at: u64, expected: f64) {
    live.update(graph).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(at))
        .unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    let progress = live.results()["p"]["progress"].as_f64().unwrap();
    assert!((progress - expected).abs() < 1e-9, "at {at}: {progress}");
}

#[tokio::test]
async fn held_start_repeats_until_release_then_finishes_the_current_pass() {
    let source = "import progress from 'NODE'; export default {
        ...progress, inputs: { ...progress.inputs, start: input(boolean(), false) }
    }";
    for key in ["start", "startPressed"] {
        let mut engine = Engine::new().unwrap();
        engine
            .register("progress", source.replace("NODE", &node_path("progress")))
            .await
            .unwrap();
        let mut g =
            every_ms(json!({"p":{"kind":"progress","settings":{"duration":0.1, key:true}}}));
        let mut live = engine.live(&g).unwrap();
        check_at(&mut live, &g, 0, 0.);
        check_at(&mut live, &g, 99, 0.99);
        check_at(&mut live, &g, 100, 0.);
        check_at(&mut live, &g, 225, 0.25);
        g.nodes[0].config.insert(key.into(), false.into());
        check_at(&mut live, &g, 226, 0.26);
        check_at(&mut live, &g, 299, 0.99);
        check_at(&mut live, &g, 300, 1.);
        check_at(&mut live, &g, 475, 1.);
        g.nodes[0].config.insert(key.into(), true.into());
        check_at(&mut live, &g, 476, 0.);
        check_at(&mut live, &g, 601, 0.25);
    }
}
