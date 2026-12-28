use crate::common::{graph, graphics, library_node, needs_graphics};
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
            "export default { settings: { value: setting(array(any()), []) },
                outputs: { value: array(vector(2)) }, execute: ({ value }) => ({ value: value }) }",
        )
        .await
        .unwrap();
    engine
        .register(
            "points",
            "export default { settings: { value: setting(array(any()), []) },
                outputs: ({ value }) => ({ value: array(
                    Array.isArray(value[0]) ? vector(value[0].length) : number(), value.length) }),
                execute: ({ value }) => ({ value: value }) }",
        )
        .await
        .unwrap();
    engine
}

fn values(object: Value) -> Values {
    serde_json::from_value(object).unwrap()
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
                &values(json!({})),
                &values(json!({"time":elapsed,"list":[1, 1, 1, 1, 1]})),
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
        assert!((out["totalDuration"].as_f64().unwrap() - 0.46).abs() < 1e-12);
    }
    assert_eq!(at(0.)["progress"], json!([0, 0, 0, 0, 0]));
    assert_eq!(at(0.46)["progress"], json!([1, 1, 1, 1, 1]));
    assert_eq!(at(0.3)["progress"][0], 1);
    assert_eq!(at(0.16)["progress"][4], 0);
}

#[tokio::test]
async fn the_earliest_element_starts_at_once_wherever_a_stagger_begins() {
    let mut engine = library(&["stagger"]).await;
    let mut starts = |settings: Value, count: usize| {
        let mut config = values(json!({"delay":100,"each":100}));
        config.extend(values(settings));
        let mut inputs = values(json!({"time":0,"list":vec![0; count]}));
        let total = {
            let out = engine.execute("stagger", &config, &inputs).unwrap();
            out["totalDuration"].as_f64().unwrap()
        };
        let mut delays = vec![f64::NAN; 0];
        for tick in 0..=(total / 10.) as i32 {
            inputs.insert("time".into(), json!(tick * 10));
            let out = engine.execute("stagger", &config, &inputs).unwrap();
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
    let from = |from: &str| json!({"from":from});
    for (settings, delays) in [
        (from("First"), vec![0., 100., 200., 300.]),
        (from("Last"), vec![300., 200., 100., 0.]),
        (from("Center"), vec![100., 0., 0., 100.]),
        (from("Center"), vec![200., 100., 0., 100., 200.]),
        (from("Edges"), vec![0., 100., 100., 0.]),
        (from("Edges"), vec![0., 100., 200., 100., 0.]),
        (json!({"delay":-100}), vec![400., 300., 200., 100., 0.]),
        (
            json!({"delay":-100,"from":"Center"}),
            vec![0., 100., 200., 100., 0.],
        ),
        (json!({"delay":0}), vec![0., 0., 0.]),
        (from("First"), vec![0.]),
        (from("Center"), vec![0.]),
    ] {
        let last = delays.iter().copied().fold(0., f64::max);
        assert_eq!(
            starts(settings.clone(), delays.len()),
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
        json!([out["progress"], out["totalDuration"]])
    };
    for from in ["First", "Center", "Edges", "Last"] {
        for by in ["Order", "Distance"] {
            let config = json!({"by":by,"from":from});
            assert_eq!(run(config.clone(), json!({"list":[]})), json!([[], 0]));
            assert_eq!(
                run(config, json!({"list":[[3, 4]],"time":0.15})),
                json!([[0.5], 0.3])
            );
        }
    }
    let row = |count: usize| json!({"list":vec![1; count]});
    for duration in [0, -50] {
        for (elapsed, on) in [
            (-0.001, [0, 0, 0]),
            (0., [1, 0, 0]),
            (0.039, [1, 0, 0]),
            (0.04, [1, 1, 0]),
            (0.08, [1, 1, 1]),
        ] {
            let mut inputs = row(3);
            inputs["time"] = json!(elapsed);
            let config = json!({"each":duration});
            assert_eq!(run(config, inputs), json!([on, 0.08]));
        }
    }
    assert_eq!(run(json!({}), json!({})), json!([null, null]));
    for (key, total) in [
        ("time", json!(0.16 + 0.3)),
        ("delay", Value::Null),
        ("each", Value::Null),
    ] {
        let mut inputs = row(5);
        inputs[key] = Value::Null;
        assert_eq!(run(json!({}), inputs), json!([null, total]), "{key}");
    }
    for delay in [0.1, 0.7, 33.3, 1e-9] {
        for duration in [0.1, 0.3, 16.7] {
            let settings = json!({"delay":delay,"each":duration});
            let mut inputs = row(7);
            inputs["time"] = run(settings.clone(), inputs.clone())[1].clone();
            assert_eq!(run(settings, inputs)[0], json!([1, 1, 1, 1, 1, 1, 1]));
        }
    }
    for (config, list, told) in [
        (json!({"delay":1e308}), json!([1, 1, 1]), "too large"),
        (
            json!({"by":"Distance"}),
            json!([[1, 2], "A"]),
            "no position",
        ),
        (
            json!({"by":"Distance"}),
            json!([[1, 2, 3, 4]]),
            "no position",
        ),
        (
            json!({"by":"Distance"}),
            json!([{"position":null}]),
            "no position",
        ),
        (
            json!({"by":"Order"}),
            json!([{"order":1}, {"size":1}]),
            "no order",
        ),
    ] {
        let refused = engine.execute("stagger", &values(config), &values(json!({"list":list})));
        assert!(refused.unwrap_err().to_string().contains(told), "{list}");
    }
}

#[tokio::test]
async fn distance_uses_points_numbers_and_records_and_order_can_group() {
    let mut engine = library(&["stagger"]).await;
    let mut run = |config: Value, elements: Value| {
        let mut settings = values(json!({"by":"Distance","delay":100,"each":100}));
        settings.extend(values(config));
        let elapsed = settings.swap_remove("time");
        let inputs = values(json!({"time":elapsed,"list":elements}));
        let out = engine.execute("stagger", &settings, &inputs).unwrap();
        (out["progress"].clone(), out["totalDuration"].clone())
    };
    let grid: Vec<_> = (0..25)
        .map(|i| [f64::from(i % 5) - 2., f64::from(i / 5) - 2.])
        .collect();
    for elapsed in [0., 90., 145., 250., 382.] {
        let expected: Vec<_> = grid
            .iter()
            .map(|[x, y]| clamp((elapsed - 100. * x.hypot(*y)) / 100.))
            .collect();
        let settings = json!({"from":"Center","time":elapsed});
        let (progress, total) = run(settings.clone(), json!(grid));
        close(&progress, &expected);
        assert!((total.as_f64().unwrap() - 100. * (8f64.sqrt() + 1.)).abs() < 1e-9);
        let boxes: Vec<_> = grid
            .iter()
            .map(|[x, z]| json!({"position":[x, 7, z],"size":1}))
            .collect();
        close(&run(settings, json!(boxes)).0, &expected);
    }
    let at = |from: &str| json!({"from":from,"time":150});
    assert_eq!(run(at("First"), json!([2, 3, 2.5])).0, json!([1, 0.5, 1]));
    assert_eq!(run(at("Last"), json!([2, 3, 2])).0, json!([1, 0.5, 1]));
    let (progress, total) = run(
        json!({"from":"Center","time":0.001}),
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
    let by_order = |elapsed: u32| json!({"by":"Order","time":elapsed});
    assert_eq!(run(by_order(150), words).0, json!([1, 1, 0.5, 0.5, 0]));
    assert_eq!(run(by_order(150), json!([9, 9, 9])).0, json!([1, 0.5, 0]));
}

#[tokio::test]
async fn a_falloff_measures_from_lines_planes_circles_and_spheres() {
    let mut engine = library(&["falloff"]).await;
    let mut run = |config: Value, places: Value| {
        let mut settings = values(json!({"reach":1,"fadeWidth":2}));
        settings.extend(values(config));
        let mut weigh = |place: &Value| {
            let inputs = values(json!({"place":place}));
            engine.execute("falloff", &settings, &inputs).unwrap()["weight"].clone()
        };
        places
            .as_array()
            .unwrap()
            .iter()
            .map(&mut weigh)
            .collect::<Value>()
    };
    let row = json!([-5., 0., 1., 1.5, 2., 3., 4.].map(|x| [x, 0.]));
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
    for soft in [0, -1] {
        let hard = json!({"fadeWidth":soft});
        close(&run(hard, row.clone()), &[1., 1., 1., 0., 0., 0., 0.]);
    }
    let unborn = json!({"shape":"Circle","reach":-1});
    close(
        &run(unborn, json!([[0, 0], [0.5, 0], [1, 0]])),
        &[0.5, 0.25, 0.],
    );
    let corners = json!([[0, 1], [0, 1.000001], [-7, 1], [0, -3], [0, 3]]);
    let up = run(json!({"rotation":90,"fadeWidth":0}), corners.clone());
    assert_eq!(up, json!([1, 0, 1, 1, 0]));
    let down = run(json!({"rotation":-90,"fadeWidth":0,"reach":-1}), corners);
    assert_eq!(down, json!([1, 1, 1, 0, 1]));
    let half = 0.5f64.sqrt();
    close(
        &run(json!({"rotation":45}), json!([[1, 1], [2, 0], [2, 2]])),
        &[
            1. - (2. * half - 1.) / 2.,
            1. - (2. * half - 1.) / 2.,
            1. - (4. * half - 1.) / 2.,
        ],
    );
    let depth = json!([[9, 9, 1], [0, 0, 2], [0, 0, 5]]);
    close(&run(json!({"tilt":90}), depth.clone()), &[1., 0.5, 0.]);
    close(
        &run(json!({"shape":"Circle","position":[0, 0, 4]}), depth),
        &[0., 0.5, 1.],
    );
    close(
        &run(
            json!({"position":[10, 0, 0]}),
            json!([{"position":[12, 5],"color":"red"}, {"position":[11, 0, 9]}, {"position":[13, 0]}]),
        ),
        &[0.5, 1., 0.],
    );
    assert_eq!(
        run(
            json!({"reach":1e308,"position":[-1e308, 0, 0]}),
            json!([[0, 0]])
        ),
        json!([1])
    );
}

#[tokio::test]
async fn a_falloff_without_a_needed_value_is_silent() {
    let mut engine = library(&["falloff"]).await;
    let mut run = |shape: &str, missing: Value| {
        let mut inputs = values(json!({"place":[1, 0]}));
        inputs.extend(values(missing));
        let config = values(json!({"shape":shape}));
        engine.execute("falloff", &config, &inputs).unwrap()["weight"].clone()
    };
    for key in ["place", "position", "reach", "fadeWidth"] {
        assert_eq!(run("Line", json!({(key):null})), Value::Null, "{key}");
    }
    for key in ["rotation", "tilt"] {
        assert_eq!(run("Line", json!({(key):null})), Value::Null);
        assert_eq!(run("Circle", json!({(key):null})), json!(1));
    }
}

#[tokio::test]
async fn a_falloff_weighs_places_on_the_graphics_card_as_it_does_elsewhere() {
    if !graphics() {
        return;
    }
    let mut engine = library(&["falloff"]).await;
    let source = format!(
        r#"import {{ computeColumns, fromRecord }} from "{}/libraries/graphics/pass.ts";
        const spread = (i, k) => 900 * ((i * [0.618034, 0.754878, 0.569840][k] + k / 3) % 1 - 0.5);
        const copy = `@group(0) @binding(0) var<uniform> count: vec4f; @group(0) @binding(1) var<storage, read> given: array<f32>;
            @group(0) @binding(2) var<storage, read_write> copied: array<f32>;
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) {{ if (id.x < u32(count.x)) {{ copied[id.x] = given[id.x]; }} }}`;
        export default {{
            settings: {{ wide: setting(number(), 3) }},
            outputs: ({{ wide }}) => ({{ ...Object.fromEntries(["near", "far"].map(name => [name, points({{ position: vector(wide) }}, "place")])), angles: array(number()) }}),
            execute({{ wide }}) {{
                const kind = points({{ position: vector(wide) }}, "place"), all = wide * 300;
                const near = Float32Array.from({{ length: all }}, (_, i) => spread(Math.floor(i / wide), i % wide));
                const {{ copied }} = computeColumns({{ code: copy, groups: Math.ceil(all / 64), numbers: Float32Array.of(all, 0, 0, 0), tables: [near], columns: {{ copied: all }} }});
                return {{ near: fromRecord(kind, {{ length: 300, position: near }}), far: fromRecord(kind, {{ length: 300, position: copied }}), angles: Array.from({{ length: 300 }}, (_, i) => i) }};
            }},
        }};"#,
        env!("CARGO_MANIFEST_DIR")
    );
    engine.register("places", source).await.unwrap();
    let limited = "export default { inputs: { list: input(array(number({ min: 0.125, max: 0.25 })), null) }, outputs: { list: array(number()) }, execute: ({ list }) => ({ list }) };";
    engine.register("limited", limited).await.unwrap();
    let mut nodes =
        json!({"places-2":{"kind":"places","settings":{"wide":2}},"places-3":{"kind":"places"}});
    let mut names = vec![];
    for wide in [2, 3] {
        for shape in ["Line", "Circle"] {
            for mode in ["Fill", "Edge"] {
                for soft in [0, 130] {
                    let mut settings = json!({"shape":shape,"mode":mode,"position":[20, -60, 35],"reach":170,"fadeWidth":soft});
                    if shape == "Line" {
                        settings["rotation"] = json!(35);
                        settings["tilt"] = json!(20);
                    }
                    let name = format!("{shape} {mode} {soft} {wide}");
                    for side in ["near", "far"] {
                        nodes[format!("{side} {name}")] = json!({"kind":"falloff","settings":settings,"inputs":{"place":format!("places-{wide}.{side}")}});
                    }
                    names.push(name);
                }
            }
        }
    }
    for side in ["near", "far"] {
        nodes[format!("{side} many")] = json!({"kind":"falloff","settings":{"shape":"Line","fadeWidth":130},"inputs":{"place":format!("places-3.{side}"),"rotation":"places-3.angles"}});
    }
    names.push("many".into());
    nodes["limited"] = json!({"kind":"limited","inputs":{"list":"far Circle Fill 130 3.weight"}});
    let mut film = engine.compile(&graph(nodes)).unwrap();
    let results = film.run().unwrap_or_else(|error| needs_graphics(error));
    let held: Vec<f64> = serde_json::from_value(results["limited"]["list"].clone()).unwrap();
    let given = results["far Circle Fill 130 3"]["weight"]
        .as_array()
        .unwrap();
    for (held, given) in held.iter().zip(given) {
        assert_eq!(*held, given.as_f64().unwrap().clamp(0.125, 0.25));
    }
    let mut between = 0;
    for name in names {
        let weights = |side: &str| -> Vec<f64> {
            serde_json::from_value(results[&format!("{side} {name}")]["weight"].clone()).unwrap()
        };
        let (near, far) = (weights("near"), weights("far"));
        assert_eq!((near.len(), far.len()), (300, 300));
        for (a, b) in near.iter().zip(&far) {
            assert!((a - b).abs() < 2e-6, "{name}: {a} {b}");
            assert!(name == "many" || *b == f64::from(*b as f32), "{name}");
        }
        assert!(near.contains(&1.) == (!name.contains("Edge")), "{name}");
        between += near.iter().filter(|n| **n > 0. && **n < 1.).count();
    }
    assert!(between > 400);
}

#[tokio::test]
async fn a_pulse_keeps_its_place_when_the_rate_changes() {
    let engine = library(&["oscillator"]).await;
    let mut graph = graph(json!({"p":{"kind":"oscillator"}}));
    graph.ticks = 1000;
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

#[tokio::test]
async fn a_tempo_learns_from_taps_and_counts_on_when_the_knob_turns() {
    let engine = library(&["tempo"]).await;
    let mut graph = graph(json!({"t":{"kind":"tempo"}}));
    graph.ticks = 1000;
    let mut live = engine.live(&graph).unwrap();
    let mut act = |graph: &mut Graph, ms: u64, tempo: Option<&str>| {
        live.refresh_at(&["t".into()], Duration::from_millis(ms))
            .unwrap();
        let frame = crate::shown::look(&mut live, &["t".into()], None);
        let (name, event) = if let Some(text) = tempo {
            let event = json!({"binding":"tempo","rules":{"min":0},"gesture":"type","begin":true,"text":text});
            ("$gemma.edit", event)
        } else {
            let button = crate::hand::controls(&frame.displays["t"], "press")[0].0;
            (button, json!({"gesture":"press", "begin":true}))
        };
        let updates = live.ui_action("t", name, &event).unwrap().values;
        graph.nodes[0].config.extend(updates);
        live.update(graph).unwrap();
        live.refresh_at(&["t".into()], Duration::from_millis(ms + 1))
            .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        ["beatPhase", "barPosition", "beatDuration"]
            .map(|port| live.results()["t"][port].as_f64().unwrap())
    };
    for ms in [3000, 3510, 3990, 4500, 5010, 5490, 6000] {
        act(&mut graph, ms, None);
    }
    assert_eq!(graph.nodes[0].config["tempo"], 120);
    let [beat, bar, length] = act(&mut graph, 6250, Some("75"));
    assert!(
        (beat - 0.5).abs() < 0.01 && (bar - 2.5).abs() < 0.01,
        "{beat} {bar}"
    );
    assert_eq!(length, 0.8);
    let [_, bar, _] = act(&mut graph, 7050, Some("240"));
    assert!((bar - 3.5).abs() < 0.01, "{bar}");
    let [beat, bar, _] = act(&mut graph, 9100, None);
    assert!(beat < 0.01 && bar < 0.01, "{beat} {bar}");
}

#[tokio::test]
async fn steps_strike_once_for_each_lit_pad_even_beside_another() {
    let mut engine = library(&["steps"]).await;
    let lit = [0, 6, 7, 15];
    let pads: Vec<_> = (0..16).map(|i| lit.contains(&i)).collect();
    let config = values(json!({"pads":pads}));
    for tick in -64..128_i32 {
        let inputs = values(json!({"position":f64::from(tick) / 16.}));
        let out = engine.execute("steps", &config, &inputs).unwrap();
        let on = lit.contains(&tick.rem_euclid(64).div_euclid(4)) && tick.rem_euclid(4) < 2;
        assert_eq!(out["on"], json!(on), "{tick}");
    }
}
