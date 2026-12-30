use crate::common::{every_ms, library_node};
use crate::hand::controls;
use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph};
use serde_json::json;
use std::time::Duration;

fn check_at(live: &mut LiveGraph, graph: &Graph, at: u64, expected: f64) {
    live.update(graph).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(at))
        .unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    let progress = live.results()["p"]["progress"][0].as_f64().unwrap();
    assert!((progress - expected).abs() < 1e-9, "at {at}: {progress}");
}

#[tokio::test]
async fn held_start_repeats_until_release_then_finishes_the_current_pass() {
    for button in [false, true] {
        let mut engine = Engine::new().unwrap();
        engine
            .register("progress", library_node("progress"))
            .await
            .unwrap();
        let mut g = every_ms(json!({"p":{"kind":"progress","values":{"duration":0.1}}}));
        let mut live = engine.live(&g).unwrap();
        let start = |live: &mut LiveGraph, graph: &mut Graph, held: bool| {
            if button {
                let frame = look(live, &["p".into()], None);
                let drag = controls(&frame.displays["p"], "drag")[0].0;
                let event = json!({"gesture":"drag","begin":held,"held":held});
                live.ui_action("p", drag, &event).unwrap();
            } else {
                graph.nodes[0].config.insert("start".into(), held.into());
            }
        };
        start(&mut live, &mut g, true);
        check_at(&mut live, &g, 0, 0.);
        check_at(&mut live, &g, 99, 0.99);
        check_at(&mut live, &g, 100, 0.);
        check_at(&mut live, &g, 225, 0.25);
        start(&mut live, &mut g, false);
        check_at(&mut live, &g, 226, 0.26);
        check_at(&mut live, &g, 299, 0.99);
        check_at(&mut live, &g, 300, 1.);
        check_at(&mut live, &g, 475, 1.);
        start(&mut live, &mut g, true);
        check_at(&mut live, &g, 476, 0.);
        check_at(&mut live, &g, 601, 0.25);
    }
}
