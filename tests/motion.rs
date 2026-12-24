mod common;
use common::library_node;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use std::time::Duration;

async fn library(names: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for name in names {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
        .register(
            "list",
            "export default { config: { value: [] }, validate: { value: () => true },
                outputs: { value: array(vector()) }, execute: ({ config }) => ({ value: config.value }) }",
        )
        .await
        .unwrap();
    engine
        .register(
            "points",
            "export default { config: { value: [] }, validate: { value: () => true },
                outputs: ({ config: { value } }) => ({ value: array(
                    Array.isArray(value[0]) ? vector(value[0].length) : number(), value.length) }),
                execute: ({ config }) => ({ value: config.value }) }",
        )
        .await
        .unwrap();
    engine
}

fn values(object: Value) -> Values {
    serde_json::from_value(object).unwrap()
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|&(a, out, b, input)| {
            json!({"from": {"node":a, "port":out}, "to": {"node":b, "port":input}})
        })
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
}

fn close(actual: &Value, expected: &[f64]) {
    let actual: Vec<f64> = serde_json::from_value(actual.clone()).unwrap();
    assert_eq!(actual.len(), expected.len(), "{actual:?} {expected:?}");
    for (a, b) in actual.iter().zip(expected) {
        assert!((a - b).abs() < 1e-12, "{actual:?} {expected:?}");
    }
}

fn clamp(n: f64) -> f64 {
    n.clamp(0., 1.)
}

#[tokio::test]
async fn letters_start_40_ms_apart_and_take_300_ms_each() {
    let mut engine = library(&["stagger"]).await;
    let mut at = |elapsed: f64| {
        engine
            .execute(
                "stagger",
                &values(json!({"elapsed":elapsed})),
                &Values::new(),
            )
            .unwrap()
    };
    for step in -10..=60 {
        let elapsed = f64::from(step) * 10.;
        let out = at(elapsed / 1000.);
        let expected: Vec<_> = (0..5)
            .map(|i| clamp((elapsed - 40. * f64::from(i)) / 300.))
            .collect();
        close(&out["progress"], &expected);
        assert!((out["total"].as_f64().unwrap() - 0.46).abs() < 1e-12);
    }
    assert_eq!(at(0.)["progress"], json!([0, 0, 0, 0, 0]));
    assert_eq!(at(0.46)["progress"], json!([1, 1, 1, 1, 1]));
    assert_eq!(at(0.3)["progress"][0], 1);
    assert_eq!(at(0.16)["progress"][4], 0);
}

#[tokio::test]
async fn the_earliest_element_starts_at_once_wherever_a_stagger_begins() {
    let mut engine = library(&["stagger"]).await;
    let mut starts = |settings: Value| {
        let mut config = values(json!({"offset":100,"duration":100}));
        config.extend(values(settings));
        let total = {
            let out = engine.execute("stagger", &config, &Values::new()).unwrap();
            out["total"].as_f64().unwrap()
        };
        let mut delays = vec![f64::NAN; 0];
        for tick in 0..=(total / 10.) as i32 {
            config.insert("elapsed".into(), json!(tick * 10));
            let out = engine.execute("stagger", &config, &Values::new()).unwrap();
            let progress: Vec<f64> = serde_json::from_value(out["progress"].clone()).unwrap();
            delays.resize(progress.len(), f64::NAN);
            for (delay, p) in delays.iter_mut().zip(progress) {
                if delay.is_nan() && p > 0. {
                    *delay = f64::from(tick - 1) * 10.;
                }
            }
        }
        (delays, total)
    };
    let from = |from: &str, elements: u32| json!({"from":from,"elements":elements});
    for (settings, delays) in [
        (from("First", 4), vec![0., 100., 200., 300.]),
        (from("Last", 4), vec![300., 200., 100., 0.]),
        (from("Center", 4), vec![100., 0., 0., 100.]),
        (from("Center", 5), vec![200., 100., 0., 100., 200.]),
        (from("Edges", 4), vec![0., 100., 100., 0.]),
        (from("Edges", 5), vec![0., 100., 200., 100., 0.]),
        (json!({"offset":-100}), vec![400., 300., 200., 100., 0.]),
        (
            json!({"offset":-100,"from":"Center"}),
            vec![0., 100., 200., 100., 0.],
        ),
        (json!({"offset":0,"elements":3}), vec![0., 0., 0.]),
        (from("First", 1), vec![0.]),
        (from("Center", 1), vec![0.]),
    ] {
        let last = delays.iter().copied().fold(0., f64::max);
        assert_eq!(
            starts(settings.clone()),
            (delays, last + 100.),
            "{settings}"
        );
    }
}

#[tokio::test]
async fn a_stagger_handles_empty_and_unusual_settings() {
    let mut engine = library(&["stagger"]).await;
    let mut run = |config: Value, inputs: Value| {
        let out = engine
            .execute("stagger", &values(config), &values(inputs))
            .unwrap();
        json!([out["progress"], out["total"]])
    };
    let none = json!({});
    assert_eq!(run(json!({"elements":0}), none.clone()), json!([[], 0]));
    assert_eq!(run(json!({}), json!({"elements":[]})), json!([[], 0]));
    for from in ["First", "Center", "Edges", "Last"] {
        for by in ["Order", "Distance"] {
            let config = json!({"by":by,"from":from});
            assert_eq!(run(config.clone(), json!({"elements":[]})), json!([[], 0]));
            assert_eq!(
                run(config, json!({"elements":[[3, 4]],"elapsed":0.15})),
                json!([[0.5], 0.3])
            );
        }
    }
    let ready = json!({"elapsed":1000});
    assert_eq!(
        run(ready.clone(), json!({"elements":2.9}))[0],
        json!([1, 1])
    );
    assert_eq!(run(ready.clone(), json!({"elements":-3})), json!([[], 0]));
    assert_eq!(
        run(ready, json!({"elements":1e9})),
        json!([null, null]),
        "a stray number must not fill the memory"
    );
    for duration in [0, -50] {
        for (elapsed, on) in [
            (-0.001, [0, 0, 0]),
            (0., [1, 0, 0]),
            (0.039, [1, 0, 0]),
            (0.04, [1, 1, 0]),
            (0.08, [1, 1, 1]),
        ] {
            let config = json!({"duration":duration,"elements":3,"elapsed":elapsed});
            assert_eq!(run(config, none.clone()), json!([on, 0.08]));
        }
    }
    assert_eq!(run(none.clone(), json!({"elapsed":null}))[0], Value::Null);
    for key in ["elements", "offset", "duration", "by", "from"] {
        assert_eq!(
            run(none.clone(), json!({(key):null})),
            json!([null, null]),
            "{key}"
        );
    }
    assert_eq!(
        run(json!({"offset":1e308}), none.clone()),
        json!([null, null])
    );
    for offset in [0.1, 0.7, 33.3, 1e-9] {
        for duration in [0.1, 0.3, 16.7] {
            let settings = json!({"offset":offset,"duration":duration,"elements":7});
            let total = run(settings.clone(), none.clone())[1].clone();
            let done = run(settings, json!({"elapsed":total}));
            assert_eq!(done[0], json!([1, 1, 1, 1, 1, 1, 1]));
        }
    }
}

#[tokio::test]
async fn distance_uses_points_numbers_and_records_and_order_can_group() {
    let mut engine = library(&["stagger"]).await;
    let mut run = |config: Value, elements: Value| {
        let mut settings = values(json!({"by":"Distance","offset":100,"duration":100}));
        settings.extend(values(config));
        let inputs = values(json!({"elements":elements}));
        let out = engine.execute("stagger", &settings, &inputs).unwrap();
        (out["progress"].clone(), out["total"].clone())
    };
    let grid: Vec<_> = (0..25)
        .map(|i| [f64::from(i % 5) - 2., f64::from(i / 5) - 2.])
        .collect();
    for elapsed in [0., 90., 145., 250., 382.] {
        let expected: Vec<_> = grid
            .iter()
            .map(|[x, y]| clamp((elapsed - 100. * x.hypot(*y)) / 100.))
            .collect();
        let settings = json!({"from":"Center","elapsed":elapsed});
        let (progress, total) = run(settings.clone(), json!(grid));
        close(&progress, &expected);
        assert!((total.as_f64().unwrap() - 100. * (8f64.sqrt() + 1.)).abs() < 1e-9);
        let boxes: Vec<_> = grid
            .iter()
            .map(|[x, z]| json!({"position":[x, 7, z],"size":1}))
            .collect();
        close(&run(settings, json!(boxes)).0, &expected);
    }
    let at = |from: &str| json!({"from":from,"elapsed":150});
    assert_eq!(run(at("First"), json!([2, 3, 2.5])).0, json!([1, 0.5, 1]));
    assert_eq!(run(at("Last"), json!([2, 3, 2])).0, json!([1, 0.5, 1]));
    let (progress, total) = run(
        json!({"from":"Center","elapsed":0.001}),
        json!([
            [0, 0],
            [1, 0],
            [2, 0],
            [3, 0],
            [0, 1],
            [1, 1],
            [2, 1],
            [3, 1]
        ]),
    );
    let started: Vec<_> = progress
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_f64().unwrap() > 0.)
        .collect();
    assert_eq!(
        started,
        [false, true, true, false, false, true, true, false]
    );
    assert!(total.as_f64().unwrap() > 100.);
    let word = |order: f64| json!({"order":order,"char":"a"});
    let words = json!([word(0.), word(0.), word(1.), word(1.), word(2.)]);
    let by_order = |elapsed: u32| json!({"by":"Order","elapsed":elapsed});
    assert_eq!(run(by_order(150), words).0, json!([1, 1, 0.5, 0.5, 0]));
    assert_eq!(run(by_order(150), json!([9, 9, 9])).0, json!([1, 0.5, 0]));
    for (config, elements) in [
        (json!({}), json!([[1, 2], "A"])),
        (json!({}), json!([[1, 2, 3, 4]])),
        (json!({}), json!([{"position":null}])),
        (json!({"by":"Order"}), json!([{"order":1}, {"size":1}])),
    ] {
        assert_eq!(run(config, elements), (Value::Null, Value::Null));
    }
}

fn wave() -> Graph {
    graph(
        json!([
            {"id":"clock","kind":"clock"},
            {"id":"title","kind":"stagger"},
            {"id":"boxes","kind":"points","config":{"value":[[0, 0], [1, 0], [2, 0]]}},
            {"id":"wave","kind":"falloff","config":{"mode":"Edge","soft":1}},
            {"id":"height","kind":"math","config":{"op":"multiply"}},
            {"id":"points","kind":"list","config":{"value":[[0, 0], [1, 0], [2, 0]]}},
            {"id":"loose","kind":"falloff","config":{"mode":"Edge","soft":1}},
            {"id":"ripple","kind":"stagger","config":{"by":"Distance"}}
        ]),
        &[
            ("clock", "value", "wave", "reach"),
            ("clock", "value", "loose", "reach"),
            ("clock", "value", "title", "elapsed"),
            ("clock", "value", "ripple", "elapsed"),
            ("boxes", "value", "wave", "elements"),
            ("points", "value", "loose", "elements"),
            ("points", "value", "ripple", "elements"),
            ("title", "progress.2", "height", "a"),
            ("wave", "weight.1", "height", "b"),
        ],
    )
}

#[tokio::test]
async fn the_same_time_gives_the_same_frame_in_any_order() {
    let mut engine = library(&["clock", "stagger", "falloff", "math", "fixed"]).await;
    let graph = wave();
    let ticks = |n: u64| Duration::from_millis(n * 50);
    let forward: Vec<_> = {
        let mut plan = engine.compile(&graph).unwrap();
        (0..=40).map(|n| plan.run_at(ticks(n)).unwrap()).collect()
    };
    for (n, frame) in forward.iter().enumerate() {
        let time = n as f64 * 0.05;
        let progress: Vec<_> = (0..5)
            .map(|i| clamp((time * 1000. - 40. * f64::from(i)) / 300.))
            .collect();
        close(&frame["title"]["progress"], &progress);
        let weights: Vec<_> = (0..3)
            .map(|x| {
                let near = clamp(1. - (f64::from(x) - time).abs());
                near * near * (3. - 2. * near)
            })
            .collect();
        close(&frame["wave"]["weight"], &weights);
        assert_eq!(frame["wave"]["weight"], frame["loose"]["weight"]);
        close(
            &json!([frame["height"]["value"]]),
            &[progress[2] * weights[1]],
        );
        assert_eq!(frame["ripple"]["progress"].as_array().unwrap().len(), 3);
    }
    for n in [40, 3, 17, 0, 9, 39, 4, 3] {
        let mut plan = engine.compile(&graph).unwrap();
        assert_eq!(plan.run_at(ticks(n)).unwrap(), forward[n as usize], "{n}");
    }
}

#[tokio::test]
async fn known_counts_get_sockets_and_others_stay_lists() {
    let mut engine = library(&["clock", "stagger", "falloff", "math", "fixed"]).await;
    let plan = engine.compile(&wave()).unwrap();
    let ports = |node: &str| plan.interfaces()[node].outputs.len();
    assert_eq!(ports("title"), 7);
    assert_eq!(ports("wave"), 4);
    assert_eq!(ports("loose"), 1);
    assert_eq!(ports("ripple"), 2);
    drop(plan);
    for (elements, expected) in [(0, 2), (1, 3), (32, 34), (33, 2), (10_000, 2)] {
        let config = values(json!({"elements":elements}));
        let spec = engine.resolve("stagger", &config).unwrap();
        assert_eq!(spec.outputs.len(), expected, "{elements}");
    }
}

#[tokio::test]
async fn a_falloff_measures_from_lines_planes_circles_and_spheres() {
    let mut engine = library(&["falloff"]).await;
    let mut run = |config: Value, elements: Value| {
        let mut settings = values(json!({"ramp":"Linear","reach":1,"soft":2}));
        settings.extend(values(config));
        let inputs = values(json!({"elements":elements}));
        let mut out = engine.execute("falloff", &settings, &inputs).unwrap();
        out.swap_remove("weight").unwrap()
    };
    let row = json!([-5, 0, 1, 1.5, 2, 3, 4]);
    let full = [1., 1., 1., 0.75, 0.5, 0., 0.];
    close(&run(json!({}), row.clone()), &full);
    close(
        &run(json!({"mode":"Edge"}), row.clone()),
        &[0., 0.5, 1., 0.75, 0.5, 0., 0.],
    );
    close(
        &run(json!({"shape":"Circle"}), row.clone()),
        &[0., 1., 1., 0.75, 0.5, 0., 0.],
    );
    close(
        &run(json!({"shape":"Circle","mode":"Edge"}), row.clone()),
        &[0., 0.5, 1., 0.75, 0.5, 0., 0.],
    );
    close(
        &run(json!({"ramp":"Smooth"}), row.clone()),
        &[1., 1., 1., 0.84375, 0.5, 0., 0.],
    );
    for soft in [0, -1] {
        let hard = json!({"soft":soft});
        close(&run(hard, row.clone()), &[1., 1., 1., 0., 0., 0., 0.]);
    }
    let unborn = json!({"shape":"Circle","reach":-1});
    close(&run(unborn, json!([0, 0.5, 1])), &[0.5, 0.25, 0.]);
    let corners = json!([[0, 1], [0, 1.000001], [-7, 1], [0, -3], [0, 3]]);
    let up = run(json!({"angle":90,"soft":0}), corners.clone());
    assert_eq!(up, json!([1, 0, 1, 1, 0]));
    let down = run(json!({"angle":-90,"soft":0,"reach":-1}), corners);
    assert_eq!(down, json!([1, 1, 1, 0, 1]));
    let half = 0.5f64.sqrt();
    close(
        &run(json!({"angle":45}), json!([[1, 1], [2, 0], [2, 2]])),
        &[
            1. - (2. * half - 1.) / 2.,
            1. - (2. * half - 1.) / 2.,
            1. - (4. * half - 1.) / 2.,
        ],
    );
    let depth = json!([[9, 9, 1], [0, 0, 2], [0, 0, 5]]);
    close(&run(json!({"tilt":90}), depth.clone()), &[1., 0.5, 0.]);
    close(
        &run(json!({"shape":"Circle","center":[0, 0, 4]}), depth),
        &[0., 0.5, 1.],
    );
    close(
        &run(
            json!({"center":[10, 0, 0]}),
            json!([{"position":[12, 5],"color":"red"}, {"position":[11, 0, 9]}, {"position":13}]),
        ),
        &[0.5, 1., 0.],
    );
    assert_eq!(run(json!({}), json!([])), json!([]));
    assert_eq!(
        run(json!({"reach":1e308,"center":[-1e308, 0, 0]}), json!([0])),
        json!([1])
    );
}

#[tokio::test]
async fn a_falloff_without_a_needed_value_is_silent() {
    let mut engine = library(&["falloff"]).await;
    let mut run = |shape: &str, missing: Value| {
        let mut inputs = values(json!({"elements":[1]}));
        inputs.extend(values(missing));
        let config = values(json!({"shape":shape}));
        engine.execute("falloff", &config, &inputs).unwrap()["weight"].clone()
    };
    for key in [
        "elements", "center", "reach", "soft", "shape", "mode", "ramp",
    ] {
        assert_eq!(run("Line", json!({(key):null})), Value::Null, "{key}");
    }
    for key in ["angle", "tilt"] {
        assert_eq!(run("Line", json!({(key):null})), Value::Null);
        assert_eq!(run("Circle", json!({(key):null})), json!([1]));
    }
    assert_eq!(
        run("Line", json!({"elements":[[1, 2], [1, 2, 3, 4]]})),
        Value::Null
    );
}

fn pull(widget: &Value, name: &str) -> Option<Value> {
    if widget["drag"]["name"] == name {
        return Some(widget["drag"]["data"].clone());
    }
    match widget {
        Value::Array(items) => items.iter().find_map(|item| pull(item, name)),
        Value::Object(fields) => fields.values().find_map(|item| pull(item, name)),
        _ => None,
    }
}

async fn drag(
    config: Value,
    points: Value,
    wired: Value,
    part: &str,
    by: [f64; 2],
) -> Option<Value> {
    let engine = library(&["falloff", "fixed"]).await;
    let mut nodes = vec![json!({"id":"f","kind":"falloff","config":config})];
    let mut wires = Vec::new();
    let mut inputs = values(wired);
    inputs.insert("elements".into(), points);
    for (port, value) in inputs {
        let kind = if value.is_array() { "points" } else { "fixed" };
        nodes.push(json!({"id":port,"kind":kind,"config":{"value":value}}));
        wires.push(json!({"from":{"node":port,"port":"value"},"to":{"node":"f","port":port}}));
    }
    let graph = serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let frame = live.render(&["f".into()]).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    let display = &frame.displays["f"];
    assert!(display["error"].is_null(), "{display}");
    let data = pull(&display["widgets"], part)?;
    let world = data["world"].as_f64().unwrap();
    let mut act = |begin: bool, [x, y]: [f64; 2]| {
        let event = json!({"x":0.5,"y":0.5,"dx":x / world,"dy":-y / world,"begin":begin,"gesture":"drag","data":data});
        json!(live.ui_action("f", part, &event).unwrap())
    };
    let config: Values = values(config);
    for (key, value) in values(act(true, [0., 0.])) {
        assert_eq!(
            config.get(&key).cloned().unwrap_or(json!([0, 0, 0])),
            value,
            "{key}"
        );
    }
    Some(act(false, by))
}

#[tokio::test]
async fn handles_on_the_scope_set_the_field_and_leave_wired_values_alone() {
    let grid = json!([[-2, -2], [2, 2]]);
    let none = json!({});
    let front = |config: Value, wired: Value, by| {
        drag(config, json!([[-2, -2], [2, 2]]), wired, "front", by)
    };
    assert_eq!(
        front(json!({"reach":2}), none.clone(), [1., 0.]).await,
        Some(json!({"reach":3,"angle":0,"tilt":0}))
    );
    assert_eq!(
        front(json!({"reach":2}), none.clone(), [-2., 2.]).await,
        Some(json!({"reach":2,"angle":90,"tilt":0}))
    );
    assert_eq!(
        front(json!({"reach":2}), none.clone(), [-2., -3.]).await,
        Some(json!({"reach":3,"angle":-90,"tilt":0}))
    );
    assert_eq!(
        front(json!({"reach":-2,"angle":90}), none.clone(), [0., -1.]).await,
        Some(json!({"reach":-3,"angle":90,"tilt":0}))
    );
    assert_eq!(
        front(json!({"reach":2}), json!({"angle":0}), [1., 5.]).await,
        Some(json!({"reach":3}))
    );
    assert_eq!(
        front(json!({"reach":2}), json!({"reach":2}), [-2., 2.]).await,
        Some(json!({"angle":90,"tilt":0}))
    );
    assert_eq!(
        front(none.clone(), json!({"angle":0,"reach":2}), [1., 0.]).await,
        None
    );
    let circle = json!({"shape":"Circle","reach":1.5});
    assert_eq!(
        front(circle.clone(), none.clone(), [-3., -2.]).await,
        Some(json!({"reach":2.5}))
    );
    assert_eq!(front(circle, json!({"reach":1}), [1., 0.]).await, None);
    let hub = |config: Value, points: Value, wired: Value| {
        drag(config, points, wired, "center", [1., 0.5])
    };
    assert_eq!(
        hub(json!({"center":[1, 1, 0]}), grid.clone(), none.clone()).await,
        Some(json!({"center":[2, 1.5, 0]}))
    );
    let ground = json!([[-2, 3, -2], [2, 3, 2]]);
    assert_eq!(
        hub(json!({"center":[1, 1, 1]}), ground, none.clone()).await,
        Some(json!({"center":[2, 1, 0.5]}))
    );
    assert_eq!(hub(none, grid, json!({"center":[0, 0]})).await, None);
}

#[tokio::test]
async fn a_pulse_keeps_its_place_when_the_rate_changes() {
    let engine = library(&["pulse"]).await;
    let mut graph = graph(json!([{"id":"p","kind":"pulse"}]), &[]);
    graph.simulation_hz = 1000;
    let mut live = engine.live(&graph).unwrap();
    let mut look = |rate: Value, ms: u64| {
        graph.nodes[0].config.insert("rate".into(), rate);
        live.update(&graph).unwrap();
        live.refresh_at(&["p".into()], Duration::from_millis(ms))
            .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        live.results()["p"]["value"].as_f64().unwrap()
    };
    for (rate, ms, phase) in [
        (0.5, 1500, 0.75),
        (0., 1500, 0.75),
        (0., 9000, 0.75),
        (2., 9000, 0.75),
        (2., 9250, 1.25),
        (-1., 9250, 1.25),
        (-1., 10_000, 0.5),
    ] {
        let expected = (1. - (std::f64::consts::TAU * phase).cos()) / 2.;
        assert!((look(json!(rate), ms) - expected).abs() < 0.02, "{ms}");
    }
}
