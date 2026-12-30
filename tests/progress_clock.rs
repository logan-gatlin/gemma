use crate::common::library_node;
use crate::fixture::Fixture;
use gemma::{Engine, Graph};
use serde_json::json;
use std::time::Duration;

async fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "trigger",
            r#"export default class {
                at = 3;
                hold = false;
                static test = 'fields at:number hold:boolean; in at hold; out value:boolean';
                execute([{ hold, at }]) {
                    const tick = Math.round(performance.now() / 1000 / delta());
                    return [{ value: hold ? tick >= at : tick === at }];
                }
            }"#,
        )
        .unwrap();
    engine
        .register("progress", library_node("progress"))
        .await
        .unwrap();
    engine
}

fn graph(hz: u32, first: u32, held: bool, duration: f64) -> Graph {
    serde_json::from_value(json!({
        "ticks":hz,
        "nodes":{
            "go":{"kind":"trigger","values":{"at":first,"hold":held}},
            "p":{"kind":"progress","inputs":{"start":"go.value"},"values":{"duration":duration}}
        }
    }))
    .unwrap()
}

#[tokio::test]
async fn playback_matches_the_tick_times_and_stays_exact_at_the_seams() {
    let mut engine = engine().await;
    for hz in [24, 30, 60, 90, 144, 1000, 44_100] {
        let length = 7;
        for held in [false, true] {
            let g = graph(hz, 3, held, f64::from(length) / f64::from(hz));
            let mut plan = engine.compile(&g).unwrap();
            for tick in 0u32..60 {
                let r = plan.run().unwrap();
                let p = &r["p"];
                let since = tick.saturating_sub(3);
                let position = if held {
                    since % length
                } else {
                    since.min(length)
                };
                let expected = f64::from(position) / f64::from(length);
                let found = p["progress"][0].as_f64().unwrap();
                assert!(
                    (found - expected).abs() < 1e-9,
                    "{hz} Hz held={held} tick {tick}: {found} {expected}"
                );
                if expected == 0. || expected == 1. {
                    assert_eq!(found, expected);
                }
            }
        }
    }
}

#[tokio::test]
async fn looping_carries_fractional_time_across_passes() {
    let mut engine = engine().await;
    let graph = graph(1000, 0, true, 0.0025);
    let mut plan = engine.compile(&graph).unwrap();
    for expected in [0., 0.4, 0.8, 0.2, 0.6, 0., 0.4] {
        assert_eq!(plan.run().unwrap()["p"]["progress"][0], expected);
    }
}

#[tokio::test]
async fn off_tick_reads_and_seeks_stand_on_the_earlier_tick() {
    let mut engine = engine().await;
    let g = graph(60, 6, true, 0.4);
    let played: Vec<_> = {
        let mut plan = engine.compile(&g).unwrap();
        (0..90).map(|_| plan.run().unwrap()["p"].clone()).collect()
    };
    let mut plan = engine.compile(&g).unwrap();
    for (tick, off) in [
        (60, 0.5),
        (60, 0.1),
        (3, 0.9),
        (30, 0.5),
        (29, 0.99),
        (30, 0.01),
        (6, 0.2),
        (5, 0.8),
        (80, 0.5),
        (0, 0.4),
    ] {
        let r = plan
            .run_at(Duration::from_secs_f64((f64::from(tick) + off) / 60.))
            .unwrap();
        assert_eq!(r["p"], played[tick as usize], "tick {tick} + {off}");
    }
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    for tick in [70, 4, 30, 31, 30, 6] {
        live.reset().unwrap();
        live.refresh_at(
            &["p".into()],
            Duration::from_secs_f64((f64::from(tick) + 0.5) / 60.),
        )
        .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(
            live.results()["p"],
            played[tick as usize],
            "live tick {tick}"
        );
    }
    let edited = graph(60, 6, true, 0.8);
    live.reset().unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(300))
        .unwrap();
    assert!((live.results()["p"]["progress"][0].as_f64().unwrap() - 0.5).abs() < 1e-9);
    live.update(&edited).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(300))
        .unwrap();
    assert!((live.results()["p"]["progress"][0].as_f64().unwrap() - 0.5).abs() < 1e-9);
    live.refresh_at(&["p".into()], Duration::from_millis(317))
        .unwrap();
    assert!((live.results()["p"]["progress"][0].as_f64().unwrap() - 13. / 48.).abs() < 1e-12);
}
