use crate::common::library_node;
use crate::hand::Hand;
use gemma::{Engine, Graph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

async fn prepare(mut engine: Engine, kind: &str) -> Engine {
    engine.register(kind, library_node(kind)).await.unwrap();
    let points = "export default {
        config: { value: [] }, validate: { value: array(vector(3)) },
        outputs: { value: array(vector(3)), first: vector(3) },
        execute: ({ config: { value } }) => ({ value, first: value[0] ?? null }),
    }";
    engine.register("points", points).await.unwrap();
    let balls = format!("export {{ default }} from '{ROOT}/tests/fixtures/balls.js';");
    engine.register("balls", balls).await.unwrap();
    let view = format!(
        "import {{ role }} from '@gemma/core';
        import {{ cameraShape, createCamera, lensShape, optics, stand }} from '{ROOT}/libraries/scene/view.js';
        export default {{
            inputs: {{ lens: role('optional', lensShape) }},
            config: {{ ...stand, ...optics, projection: 'Perspective' }}, outputs: {{ camera: cameraShape }},
            execute({{ inputs, connected, config }}) {{
                const lens = connected.includes('lens') ? inputs.lens : config;
                return {{ camera: createCamera({{ ...stand, up: [0, 1, 0], ...config, ...lens, lens: lens.projection }}) }};
            }},
        }}"
    );
    engine.register("view", view).await.unwrap();
    engine
}

async fn library(kind: &str) -> Engine {
    prepare(Engine::new().unwrap(), kind).await
}

async fn editor(kind: &str) -> Engine {
    let prelude = include_str!("../src/prelude.js");
    prepare(
        Engine::for_editor(prelude, Duration::from_secs(5)).unwrap(),
        kind,
    )
    .await
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn camera(engine: &mut Engine, kind: &str, config: Value, inputs: Value) -> Value {
    let result = engine.execute(kind, &values(config), &values(inputs));
    result.unwrap()["camera"].clone()
}

fn project(engine: &mut Engine, camera: &Value, point: Value) -> Values {
    let inputs = values(json!({"camera": camera, "place": point}));
    engine
        .execute("project-point", &Values::new(), &inputs)
        .unwrap()
        .into_iter()
        .collect()
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b))
        }
        (Value::Number(a), Value::Number(b)) => {
            let [a, b] = [a, b].map(|n| n.as_f64().unwrap());
            (a - b).abs() <= 1e-9 * b.abs().max(1.)
        }
        _ => a == b,
    }
}

#[tokio::test]
async fn every_wired_input_takes_over_its_setting() {
    let mut engine = library("camera").await;
    let mut view = |inputs: Value| camera(&mut engine, "camera", json!({}), inputs);
    assert_eq!(
        view(json!({"position": [1, 2, 3]}))["eye"],
        json!([1, 2, 3])
    );
    let lens =
        json!({"projection":"Orthographic","angle":40,"height":11,"frame":[8,9],"clip":[1,2]});
    let seen = view(json!({"lens": lens}));
    assert_eq!(
        [&seen["height"], &seen["frame"]],
        [&json!(11), &json!([8, 9])]
    );
    for input in ["position", "target", "lens"] {
        assert!(view(json!({input: null})).is_null(), "{input}");
    }
}

fn front(lens: &str) -> Value {
    json!({
        "position": [0, 0, 10], "target": [0, 0, 0], "projection": lens, "angle": 90, "height": 20,
        "frame": [200, 100], "clip": [1, 100],
    })
}

#[tokio::test]
async fn landmarks_fall_where_the_lens_puts_them() {
    let mut engine = library("project-point").await;
    let shared = [
        ([0., 0., 0.], [0., 0.], 10., true),
        ([10., 5., 0.], [50., 25.], 10., true),
        ([20., 10., 0.], [100., 50.], 10., true),
        ([-20., -10., 0.], [-100., -50.], 10., true),
        ([20.001, 0., 0.], [100.005, 0.], 10., false),
        ([0., 0., 9.], [0., 0.], 1., true),
        ([0., 0., 9.001], [0., 0.], 0.999, false),
        ([0., 0., -90.], [0., 0.], 100., true),
        ([0., 0., -90.001], [0., 0.], 100.001, false),
    ];
    let perspective = [
        ([10., 5., -10.], [25., 12.5], 20., true),
        ([30., 0., -20.], [50., 0.], 30., true),
        ([3., 0., 10.], [100_000., 0.], 0., false),
        ([3., 0., 12.], [100_000., 0.], -2., false),
        ([-3., 0., 12.], [-100_000., 0.], -2., false),
        ([0., 0., 10.], [0., -100_000.], 0., false),
    ];
    let orthographic = [
        ([10., 5., -50.], [50., 25.], 60., true),
        ([10., 5., 12.], [50., 25.], -2., false),
        ([0., 0., 10.], [0., 0.], 0., false),
    ];
    for (lens, own) in [
        ("Perspective", &perspective[..]),
        ("Orthographic", &orthographic),
    ] {
        let view = camera(&mut engine, "view", front(lens), json!({}));
        assert!(close(&view["height"], &json!(20)), "{view}");
        for &(point, position, depth, visible) in shared.iter().chain(own) {
            let seen = project(&mut engine, &view, json!(point));
            let expected = json!([position, depth, visible]);
            let found = json!([seen["position"], seen["depth"], seen["visible"]]);
            assert!(close(&found, &expected), "{lens} {point:?}: {found}");
        }
    }
    let view = camera(&mut engine, "view", front("Perspective"), json!({}));
    for (view, point) in [(&view, Value::Null), (&Value::Null, json!([0, 0, 0]))] {
        assert_eq!(
            json!(project(&mut engine, view, point)),
            json!({"position": null, "depth": null, "visible": null})
        );
    }
}

#[tokio::test]
async fn the_matrix_the_inverse_and_the_projection_are_one_camera() {
    let mut engine = Engine::new().unwrap();
    let source = r#"
        import { createCamera, lenses, project, projectLine, unproject } from "VIEW";
        let seed = 1;
        const random = (from, to) => from + (to - from) * ((seed = seed * 48271 % 2147483647) / 2147483647);
        const point = () => [0, 1, 2].map(() => random(-10, 10));
        const far = (a, b) => Math.max(...a.map((n, i) => Math.abs(n - b[i]) / Math.max(1, Math.abs(b[i]))));
        export default { outputs: { checked: number(), worst: number() }, execute() {
          let checked = 0, worst = 0;
          for (let i = 0; i < 4000; i++) {
            const camera = createCamera({
              position: point(), target: point(), up: point(), lens: lenses[i % 2], angle: random(5, 165), height: random(1, 30),
              frame: [random(1, 3000), random(1, 3000)], clip: [0.1, random(5, 100)],
            });
            const { matrix: m, frame: [width, height], eye, forward, right, up } = camera;
            const at = point(), { position, depth, state } = project(camera, at);
            const [x, y, z, w] = [0, 1, 2, 3].map(row => m[row] * at[0] + m[4 + row] * at[1] + m[8 + row] * at[2] + m[12 + row]);
            const axes = [right, up, forward].flatMap((a, i, all) => all.map(b => a.reduce((sum, n, k) => sum + n * b[k], 0)));
            const center = eye.map((n, k) => n + forward[k] * camera.distance);
            const errors = [far(axes, [1, 0, 0, 0, 1, 0, 0, 0, 1]), far(project(camera, center).position, [width / 2, height / 2])];
            if (depth > 0.1 && position.every(n => Math.abs(n) < 1e5)) {
              const inside = [x / w, y / w].every(n => Math.abs(n) <= 1) && z / w >= 0 && z / w <= 1;
              if (inside !== (state === "visible")) throw Error("clip space disagrees about " + JSON.stringify([camera, at]));
              errors.push(far([(x / w + 1) / 2 * width, (1 - y / w) / 2 * height], position));
              errors.push(far(unproject(camera, position, depth), at));
              checked++;
            }
            worst = Math.max(worst, ...errors);
            const line = projectLine(camera, at, point());
            if (line && !line.flat().every(Number.isFinite)) throw Error("unbounded line");
          }
          return { checked, worst };
        } };"#;
    let source = source.replace("VIEW", &format!("{ROOT}/libraries/scene/view.js"));
    engine.register("probe", source).await.unwrap();
    let result = engine
        .execute("probe", &Values::new(), &Values::new())
        .unwrap();
    assert!(result["checked"].as_f64().unwrap() > 1000., "{result:?}");
    assert!(result["worst"].as_f64().unwrap() < 1e-7, "{result:?}");
}

#[tokio::test]
async fn a_view_without_a_roll_or_a_direction_is_still_defined() {
    let mut engine = library("camera").await;
    let axes = |view: &Value| json!([view["right"], view["up"], view["forward"]]);
    for (config, expected) in [
        (
            json!({"position":[0,5,0]}),
            json!([[1, 0, 0], [0, 0, -1], [0, -1, 0]]),
        ),
        (
            json!({"position":[0,-5,0]}),
            json!([[1, 0, 0], [0, 0, 1], [0, 1, 0]]),
        ),
    ] {
        let view = camera(&mut engine, "camera", config.clone(), json!({}));
        assert!(close(&axes(&view), &expected), "{config}: {}", axes(&view));
    }
    let on_target = json!({"position":[1,2,3],"target":[1,2,3]});
    assert!(camera(&mut engine, "camera", on_target, json!({})).is_null());
    let reach = engine.resolve("camera", &values(json!({"reach":0})));
    assert!(reach.is_err());
}

#[tokio::test]
async fn every_lens_makes_a_camera() {
    let mut engine = library("lens").await;
    for config in [
        json!({"viewAngle":0}),
        json!({"viewAngle":180}),
        json!({"projection":"Orthographic","viewHeight":-1}),
        json!({"size":[0,1080]}),
        json!({"clipping":[0,10]}),
        json!({"clipping":[10,10]}),
    ] {
        let result = engine.execute("lens", &values(config.clone()), &Values::new());
        let lens = json!({"lens": result.unwrap()["lens"]});
        let view = camera(&mut engine, "view", json!({}), lens);
        assert!(!view.is_null(), "{config}");
    }
}

fn graph(nodes: Value, wires: &[[&str; 4]]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(
            |[a, out, b, input]| json!({"from":{"node":a,"port":out},"to":{"node":b,"port":input}}),
        )
        .collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": wires})).unwrap()
}

#[tokio::test]
async fn a_depth_map_hides_what_lies_behind_its_surfaces() {
    let mut engine = library("project-point").await;
    for (tolerance, visible) in [(0., false), (70., false), (101., true)] {
        let graph = graph(
            json!([
                {"id":"camera","kind":"view"}, {"id":"balls","kind":"balls"},
                {"id":"project","kind":"project-point","config":{"tolerance":tolerance}},
            ]),
            &[
                ["camera", "camera", "balls", "camera"],
                ["camera", "camera", "project", "camera"],
                ["balls", "centers", "project", "place"],
                ["balls", "depths", "project", "depthMap"],
            ],
        );
        let mut plan = engine.compile(&graph).unwrap();
        let results = plan.run().unwrap();
        let seen = results["project"]["visible"].as_array().unwrap().clone();
        assert_eq!(
            [&seen[0], &seen[2]],
            [visible, visible],
            "{tolerance}: {seen:?}"
        );
        let MediaBuffer::F32(depths) = plan.read_buffer("balls", "depths", Some("r32f")).unwrap()
        else {
            panic!("a depth map holds floats");
        };
        assert_eq!(depths.len(), 160 * 90);
    }
}

#[tokio::test]
async fn points_on_a_surface_are_visible_at_any_slope() {
    let mut engine = library("project-point").await;
    let ground: Vec<_> = (0..400)
        .map(|i| {
            [
                f64::from(i % 20) * 37. - 150.,
                0.,
                f64::from(i / 20) * 19. + 120.,
            ]
        })
        .collect();
    let lift = |dy: f64| {
        json!(
            ground
                .iter()
                .map(|[x, y, z]| [*x, y + dy, *z])
                .collect::<Vec<_>>()
        )
    };
    for (lens, eye) in [
        ("Perspective", json!([500, 400, 700])),
        ("Perspective", json!([400, 40, 900])),
        ("Orthographic", json!([500, 400, 700])),
        ("Orthographic", json!([0, 900, 200])),
    ] {
        {
            let nodes = |points: Value, frame: Value| {
                json!([
                    {"id":"camera","kind":"view","config":{"projection":lens,"position":eye}},
                    {"id":"other","kind":"view","config":{"projection":lens,"position":eye,"frame":frame}},
                    {"id":"balls","kind":"balls"}, {"id":"points","kind":"points","config":{"value":points}},
                    {"id":"project","kind":"project-point"}, {"id":"free","kind":"project-point"},
                ])
            };
            let wires = [
                ["camera", "camera", "project", "camera"],
                ["camera", "camera", "free", "camera"],
                ["other", "camera", "balls", "camera"],
                ["balls", "depths", "project", "depthMap"],
                ["points", "value", "project", "place"],
                ["points", "value", "free", "place"],
            ];
            let mut run = |points: Value, frame: Value| {
                let graph = graph(nodes(points, frame), &wires);
                let results = engine.compile(&graph).unwrap().run().unwrap();
                (results["project"].clone(), results["free"].clone())
            };
            let same = json!([1920, 1080]);
            let (seen, free) = run(lift(0.), same.clone());
            let count = |values: &Value| {
                values
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|v| **v == json!(true))
                    .count()
            };
            assert!(count(&free["visible"]) > 100, "{eye} {lens}");
            assert_eq!(seen, free, "{eye} {lens}");
            let (seen, free) = run(lift(-60.), same);
            assert!(count(&free["visible"]) > 100, "{eye} {lens}");
            assert_eq!(count(&seen["visible"]), 0, "{eye} {lens}");
            assert_eq!(
                [&seen["position"], &seen["depth"]],
                [&free["position"], &free["depth"]]
            );
            let (seen, free) = run(lift(0.), json!([1080, 1080]));
            assert_eq!(seen["visible"], json!(vec![Value::Null; ground.len()]));
            assert_eq!(seen["position"], free["position"]);
            let (seen, free) = run(lift(0.), json!([16, 9]));
            assert_eq!(seen, free, "{eye} {lens}");
        }
    }
}

#[tokio::test]
async fn the_controls_follow_the_pointer_and_leave_cables_alone() {
    let still = [0., 0.];
    let nodes = json!([{"id":"c","kind":"camera"}, {"id":"p","kind":"points","config":{"value":[[900,200,-300]]}}]);
    let mut hand = Hand::new(editor("camera").await, graph(nodes, &[]));
    for (action, way) in [
        ("movePosition", [17., -36.]),
        ("moveTarget", [-31., 11.]),
        ("raisePosition", [0., 20.]),
        ("raiseTarget", [0., -25.]),
    ] {
        let from = hand.grip(action).unwrap();
        hand.drag(action, still, &[way]);
        let to = hand.grip(action).unwrap();
        for i in [0, 1] {
            let off = to[i] - from[i] - way[i];
            assert!(off.abs() < 0.8, "{action}: {from:?} to {to:?}");
        }
    }
    hand.drag("movePosition", still, &[[1120., 1120.]]);
    let reach = hand.setting("reach").as_f64().unwrap();
    for axis in [0, 2] {
        let place = hand.setting("position")[axis].as_f64().unwrap();
        assert!(place > 1000. && place <= reach, "{place} {reach}");
    }

    hand.set(json!({"position":[1,2,8],"target":[1,2,3]}));
    hand.drag("orbit", still, &[[28., 16.]]);
    let eye: [f64; 3] = serde_json::from_value(hand.setting("position").clone()).unwrap();
    assert!(eye[0] < 0. && eye[1] > 2.5, "{eye:?}");
    hand.set(json!({"position":[1,2,8]}));
    hand.drag("orbit", still, &[[-142., 0.]]);
    let eye = hand.setting("position");
    assert!(close(eye, &json!([6, 2, 3])), "{eye}");
    hand.drag("orbit", still, &[[0., 4000.]]);
    let eye: [f64; 3] = serde_json::from_value(hand.setting("position").clone()).unwrap();
    assert!(eye[1] > 6.99 && eye[0] > 1., "{eye:?}");

    hand.set(json!({"position":[0,0,30000]}));
    for (action, reach) in [("closer", 50_000), ("wider", 100_000)] {
        hand.act(action, json!({"gesture":"press"}));
        assert_eq!(*hand.setting("reach"), reach);
    }
    hand.set(json!({"position":[0,0,3],"reach":5}));
    assert_eq!(hand.drag("raisePosition", still, &[]), json!({}));

    hand.wire(&[["p", "first", "c", "position"]]);
    for action in ["movePosition", "raisePosition", "orbit"] {
        assert_eq!(
            hand.drag(action, still, &[[14., 14.]]),
            json!({}),
            "{action}"
        );
        assert_eq!(hand.grip(action), None);
    }
}
