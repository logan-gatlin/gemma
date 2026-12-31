use crate::common::{every_ms, library_node};
use crate::fixture::Fixture;
use crate::patience::until;
use gemma::Project;
use serde_json::{Value, json};
use std::{f64::consts::PI, time::Duration};

fn area(contour: &Value) -> f64 {
    let knots: Vec<[f64; 6]> = serde_json::from_value(contour["knots"].clone()).unwrap();
    let mut sum = 0.0;
    for (i, a) in knots.iter().enumerate() {
        let b = knots[(i + 1) % knots.len()];
        let bend = [
            [a[0], a[1]],
            [a[0] + a[4], a[1] + a[5]],
            [b[0] + b[2], b[1] + b[3]],
            [b[0], b[1]],
        ];
        let place = |t: f64| {
            let u = 1.0 - t;
            let share = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            [0, 1].map(|n| (0..4).map(|k| share[k] * bend[k][n]).sum::<f64>())
        };
        for step in 0..64 {
            let [from, to] = [step, step + 1].map(|n| place(f64::from(n) / 64.0));
            sum += (from[0] * to[1] - to[0] * from[1]) / 2.0;
        }
    }
    sum
}

#[test]
fn a_ring_becomes_two_closed_lines() {
    let ring = "export default class {
        static test = 'out image:texture';
        execute() {
            const shown = performance.now() > 5;
            const data = Array.from({ length: 40000 }, (_, i) => {
                const far = Math.hypot(i % 200 - 99.5, Math.floor(i / 200) - 99.5);
                const light = shown * 255 * Math.min(1, Math.max(0, Math.min(80.5 - far, far - 39.5)));
                return [light, light, light, 255];
            });
            return { image: { width: 200, height: 200, data: Uint8Array.from(data.flat()) } };
        }
    };";
    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut engine = project.engine(&Default::default()).unwrap();
    engine.fixture("ring", ring).unwrap();
    engine
        .register_at("trace", &library_node("trace"), None)
        .unwrap();
    let graph = every_ms(json!({
        "ring": { "kind": "ring" },
        "one": { "kind": "trace", "inputs": { "image": "ring.image" } },
        "none": { "kind": "trace" },
    }));
    let mut graph = engine.live(&graph).unwrap();
    let ids = ["ring", "one", "none"].map(Into::into);
    until(|| {
        let tick = graph.step().unwrap().tick.unwrap();
        graph.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        assert_eq!(graph.errors(), &Default::default());
        graph.results()["one"]
            .get("path")
            .and_then(|path| path["contours"].as_array())
            .is_some_and(|lines| !lines.is_empty())
    });
    let results = graph.results();
    assert!(!results["none"].contains_key("path"));
    let lines = results["one"]["path"]["contours"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    for (line, radius) in lines.iter().zip([80.0, 40.0_f64]) {
        assert_eq!(line["closed"], true);
        let share = area(line).abs() / (PI * radius * radius);
        assert!((share - 1.0).abs() < 0.01, "{share}");
    }
}
