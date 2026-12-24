mod common;
use common::library_node;
use gemma::{Engine, Graph};
use serde_json::json;
use std::time::Duration;

async fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "trigger",
            r#"export default {
                stateful: true, config: {at:3, hold:false}, outputs: {value:boolean()},
                execute: ({tick,config}) => ({value:config.hold ? tick>=config.at : tick===config.at})
            }"#,
        )
        .await
        .unwrap();
    engine
        .register("progress", library_node("progress"))
        .await
        .unwrap();
    engine
}

fn graph(hz: u32, first: u32, held: bool, duration: f64) -> Graph {
    serde_json::from_value(json!({
        "nodes": [
            {"id": "go", "kind": "trigger", "config": {"at": first, "hold": held}},
            {"id": "p", "kind": "progress", "config": {"duration": duration}}
        ],
        "connections": [
            {"from": {"node": "go", "port": "value"}, "to": {"node": "p", "port": "start"}}
        ],
        "simulation_hz": hz,
    }))
    .unwrap()
}

#[tokio::test]
async fn playback_matches_the_tick_times_and_stays_exact_at_the_seams() {
    for hz in [24, 30, 60, 90, 144, 1000, 44_100] {
        let ms = |tick: u32| f64::from(tick) * 1000. / f64::from(hz);
        let length = 7;
        for held in [false, true] {
            let mut engine = engine().await;
            let g = graph(hz, 3, held, ms(length));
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
                let found = p["progress"].as_f64().unwrap();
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
async fn an_old_loop_setting_cannot_keep_a_short_press_running() {
    let mut engine = engine().await;
    let mut g = graph(1000, 0, false, 100.);
    g.nodes[1].config.insert("loop".into(), true.into());
    let mut plan = engine.compile(&g).unwrap();
    let result = plan.run_at(Duration::from_millis(150)).unwrap();
    assert_eq!(result["p"]["progress"], 1.);
}

#[tokio::test]
async fn looping_carries_fractional_time_across_passes() {
    let mut engine = engine().await;
    let graph = graph(1000, 0, true, 2.5);
    let mut plan = engine.compile(&graph).unwrap();
    for expected in [0., 0.4, 0.8, 0.2, 0.6, 0., 0.4] {
        assert_eq!(plan.run().unwrap()["p"]["progress"], expected);
    }
}

#[tokio::test]
async fn off_tick_reads_and_seeks_stand_on_the_earlier_tick() {
    let mut engine = engine().await;
    let g = graph(60, 6, true, 400.);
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
    let edited = graph(60, 6, true, 800.);
    live.reset().unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(300))
        .unwrap();
    assert_eq!(live.results()["p"]["progress"], 0.5);
    live.update(&edited).unwrap();
    live.refresh_at(&["p".into()], Duration::from_millis(300))
        .unwrap();
    assert_eq!(live.results()["p"]["progress"], 0.5);
    live.refresh_at(&["p".into()], Duration::from_millis(317))
        .unwrap();
    assert!((live.results()["p"]["progress"].as_f64().unwrap() - 13. / 48.).abs() < 1e-12);
}
