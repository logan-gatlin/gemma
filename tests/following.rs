use crate::common::library_node;
use crate::fixture::Fixture;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

const RATES: [u32; 4] = [24, 60, 120, 500];
static FORMULAS: AtomicUsize = AtomicUsize::new(0);

async fn track(
    engine: &mut Engine,
    kind: &str,
    hz: u32,
    config: Value,
    value: &str,
    port: &str,
) -> Vec<Value> {
    let plain = if port == "start" { "boolean" } else { "number" };
    let (shape, value) = value.split_once(" = ").unwrap_or((plain, value));
    let source = format!(
        "export default class {{
            static test = 'out value:{shape}';
            execute() {{
            const t = performance.now() / 1000; return {{ value: {value} }}; }}
        }}"
    );
    let of = FORMULAS.fetch_add(1, Ordering::Relaxed);
    let [from, to] = ["source", "node"].map(|kind| format!("{kind}{of}"));
    engine.fixture(&from, source).unwrap();
    engine.register(&to, library_node(kind)).await.unwrap();
    let graph: Graph = serde_json::from_value(json!({
        "ticks":hz,
        "nodes":{
            "source":{"kind":from},
            "node":{"kind":to,"inputs":{port:"source.value"},"values":config}
        }
    }))
    .unwrap();
    let mut plan = engine.compile(&graph).unwrap();
    (0..=4 * hz)
        .map(|_| {
            let mut results: BTreeMap<String, Values> = plan.run().unwrap();
            crate::common::row(&results.remove("node").unwrap())
        })
        .collect()
}

fn near(found: &Value, expected: f64, why: &str) {
    let found = found.as_f64().unwrap();
    assert!((found - expected).abs() < 1e-9, "{why}: {found} {expected}");
}

#[tokio::test]
async fn smooth_covers_all_but_a_hundredth_of_a_jump_in_its_time_at_every_rate() {
    let mut engine = Engine::new().unwrap();
    for hz in RATES {
        let config = json!({"rise":0.5,"fall":2});
        let run = track(
            &mut engine,
            "smooth",
            hz,
            config,
            "t >= 1 && t < 2 ? 10 : 0",
            "value",
        )
        .await;
        let at = |seconds: f64| &run[(seconds * f64::from(hz)) as usize]["result"];
        near(at(1.), 0., "before the jump shows");
        near(at(1.25), 9., "half the rise");
        near(at(1.5), 9.9, "the rise");
        near(at(3.), 9.999 * 0.1, "half the fall");
        near(at(4.), 9.999 * 0.01, "the fall");
    }
}

#[tokio::test]
async fn smooth_goes_on_after_a_moment_without_its_rise() {
    let mut engine = Engine::new().unwrap();
    let source = "export default class {
        static test = 'out value:number rise:number';
        execute() {
        const t = performance.now() / 1000;
        return { value: t < 1 ? 0 : 1, rise: t > 1.025 && t < 1.045 ? undefined : 1 }; }
    }";
    engine.fixture("source", source).unwrap();
    engine
        .register("smooth", library_node("smooth"))
        .await
        .unwrap();
    let graph: Graph = serde_json::from_value(json!({
        "ticks":100,
        "nodes":{
            "source":{"kind":"source"},
            "smooth":{"kind":"smooth","inputs":{"value":"source.value","rise":"source.rise"}}
        }
    }))
    .unwrap();
    let mut plan = engine.compile(&graph).unwrap();
    let runs = (0..=110).map(|_| plan.run().unwrap()["smooth"].get("result").cloned());
    let shown: Vec<_> = runs.collect();
    assert!(shown[103].is_none() && shown[104].is_none());
    near(
        shown[110].as_ref().unwrap(),
        1. - 0.01f64.powf(0.08),
        "eight of ten steps",
    );
}

#[tokio::test]
async fn a_vector_and_a_color_glide_part_by_part_and_a_color_like_paint() {
    let mut engine = Engine::new().unwrap();
    let mut run = async |config: Value, value: &str| {
        let run = track(&mut engine, "smooth", 60, config, value, "value").await;
        let numbers = |at: &Value| serde_json::from_value::<Vec<f64>>(at["result"].clone());
        run.iter()
            .map(|at| numbers(at).unwrap())
            .collect::<Vec<_>>()
    };
    let close = |found: &[f64], expected: &[f64]| {
        let near = found
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-9);
        assert!(
            near && found.len() == expected.len(),
            "{found:?} {expected:?}"
        );
    };
    let (even, uneven) = (json!({"rise":0.5,"fall":0.5}), json!({"rise":0.5,"fall":1}));
    let glide = "color = t < 1 ? [1,0,0,1] : [0,0,1,0.5]";
    let glass = run(even, glide).await;
    close(&glass[60], &[1., 0., 0., 1.]);
    close(&glass[75], &[0.1 / 0.55, 0., 0.45 / 0.55, 0.55]);
    let quick = run(json!({"rise":0.1,"fall":0.1}), glide).await;
    assert_eq!(quick[240], [0., 0., 1., 0.5]);
    let place = "vector2 = t < 1 ? [0,10] : [10,0]";
    close(&run(uneven, place).await[90], &[9.9, 1.]);
    let vector = run(json!({}), "vector3|color = [10,20,30]").await;
    assert_eq!(vector[0], [10., 20., 30.]);
}

#[tokio::test]
async fn spring_follows_the_exact_swing_at_every_rate() {
    let mut engine = Engine::new().unwrap();
    for hz in RATES {
        for bounce in [0., 0.3, 1.] {
            let config = json!({"settle":0.8,"bounce":bounce});
            let run = track(&mut engine, "spring", hz, config, "t >= 1 ? 1 : 0", "value").await;
            let loss = -f64::ln(bounce);
            let damping = if bounce > 0. {
                loss / loss.hypot(std::f64::consts::PI)
            } else {
                1.
            };
            let ring = (1. - damping * damping).sqrt();
            for (tick, out) in run.iter().enumerate().skip(hz as usize) {
                let turn = (tick as f64 / f64::from(hz) - 1.) / 0.8 * std::f64::consts::TAU;
                let sway = if ring > 0. {
                    (ring * turn).cos() + damping / ring * (ring * turn).sin()
                } else {
                    1. + turn
                };
                near(&out["result"], 1. - (-damping * turn).exp() * sway, "swing");
            }
            let top = run.iter().map(|out| out["result"].as_f64().unwrap());
            let top = top.fold(0., f64::max);
            assert!(
                top <= 1. + bounce + 1e-9 && top > 1. + bounce - 0.02,
                "{top}"
            );
        }
    }
    for (value, highest) in [
        ("vector3 = t < 1 ? [0,0,0] : [1,1,1]", 1.6),
        ("color = t < 1 ? [0,0,0,1] : [1,1,1,1]", 1.),
    ] {
        let config = json!({"settle":0.5,"bounce":0.6});
        let run = track(&mut engine, "spring", 500, config, value, "value").await;
        let top = run.iter().map(|out| out["result"][0].as_f64().unwrap());
        let top = top.fold(0., f64::max);
        assert!(top <= highest && top > highest - 0.01, "{value}: {top}");
    }
}

#[tokio::test]
async fn accumulate_adds_a_rate_without_drift() {
    let mut engine = Engine::new().unwrap();
    for hz in RATES {
        for (rate, expected) in [
            ("0.1", 0.4),
            ("-7", -28.),
            ("t < 1 ? 1e15 : 0.1", 1e15 + 0.3),
        ] {
            let run = track(&mut engine, "accumulate", hz, json!({}), rate, "rate").await;
            assert_eq!(run[0]["total"], 0);
            let total = run.last().unwrap()["total"].as_f64().unwrap();
            assert!(
                ((total - expected) / expected).abs() < 3e-16,
                "{rate} at {hz}: {total}"
            );
        }
    }
}

#[tokio::test]
async fn history_reads_the_past_between_the_ticks() {
    let mut engine = Engine::new().unwrap();
    for hz in RATES {
        let run = track(
            &mut engine,
            "history",
            hz,
            json!({"back":0.7,"count":3}),
            "t",
            "value",
        )
        .await;
        for (tick, expected) in [(hz / 2, [0., 0.15, 0.5]), (4 * hz, [3.3, 3.65, 4.])] {
            let history = run[tick as usize]["history"].as_array().unwrap();
            for (found, expected) in history.iter().zip(expected) {
                near(found, expected, "history");
            }
        }
    }
}

async fn after_a_leap(kind: &str, port: &str, value: &str, config: Value) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        "export default class {{ static test = 'out value:number'; execute() {{ return {{ value: {value} }}; }} }}"
    );
    engine.fixture("source", source).unwrap();
    engine.register(kind, library_node(kind)).await.unwrap();
    let graph: Graph = serde_json::from_value(json!({
        "ticks":120,
        "nodes":{
            "source":{"kind":"source"},
            "node":{"kind":kind,"inputs":{port:"source.value"},"values":config}
        }
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let [half, two] = [0.5, 2.].map(Duration::from_secs_f64);
    live.advance_to(half, 1000).unwrap();
    live.play_to(two).unwrap();
    live.refresh_at(&["node".into()], two).unwrap();
    crate::common::row(&live.results()["node"])
}

#[tokio::test]
async fn accumulate_counts_the_ticks_that_a_leap_left_out() {
    let found = after_a_leap("accumulate", "rate", "2", json!({})).await;
    near(&found["total"], 4., "total");
}

#[tokio::test]
async fn history_reads_the_ticks_that_a_leap_left_out() {
    let config = json!({"back":1,"count":3});
    let found = after_a_leap("history", "value", "performance.now() / 1000", config).await;
    for (i, expected) in [1., 1.5, 2.].into_iter().enumerate() {
        near(&found["history"][i], expected, "history");
    }
}

#[tokio::test]
async fn noise_is_even_between_0_and_1_and_has_no_jumps() {
    let mut engine = Engine::new().unwrap();
    let run = track(
        &mut engine,
        "noise",
        1000,
        json!({"seed":7}),
        "t * 1000",
        "place",
    )
    .await;
    let fine = track(
        &mut engine,
        "noise",
        1000,
        json!({"seed":7}),
        "t * 10",
        "place",
    )
    .await;
    let values = |run: &[Value]| -> Vec<f64> {
        run.iter()
            .map(|out| out["value"].as_f64().unwrap())
            .collect()
    };
    let (far, fine) = (values(&run), values(&fine));
    for tenth in 1..9 {
        let low = f64::from(tenth) / 10.;
        let share = far.iter().filter(|n| **n >= low && **n < low + 0.1).count();
        assert!((300..700).contains(&share), "{share} from {low}");
    }
    assert!(far.iter().all(|n| (0. ..=1.).contains(n)));
    assert!(fine.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 0.03));
}

#[tokio::test]
async fn an_envelope_passes_its_points_at_the_same_time_at_every_rate() {
    let mut engine = Engine::new().unwrap();
    for hz in RATES {
        let config = json!({"attack":0.5,"decay":0.5,"sustain":0.4,"release":0.5});
        let start = "t >= 0.5 && t < 2.5 || t >= 3.25 && t < 3.5";
        let run = track(&mut engine, "envelope", hz, config, start, "start").await;
        for (time, value) in [
            (0.25, 0.),
            (0.5, 0.),
            (0.75, 0.5),
            (1., 1.),
            (1.25, 0.7),
            (1.5, 0.4),
            (2.5, 0.4),
            (2.75, 0.2),
            (3., 0.),
            (3.5, 0.5),
            (4., 0.),
        ] {
            let tick = (time * f64::from(hz)) as usize;
            near(&run[tick]["value"], value, &format!("{hz} Hz at {time}"));
        }
    }
}
