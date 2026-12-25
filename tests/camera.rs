use crate::common::library_node;
use crate::shown::look;
use gemma::{Engine, Graph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

async fn prepare(mut engine: Engine) -> Engine {
    for kind in ["camera", "lens", "project-point"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let points = "export default {
        config: { value: [] }, validate: { value: array(vector(3)) },
        outputs: { value: array(vector(3)), first: vector(3) },
        execute: ({ config: { value } }) => ({ value, first: value[0] ?? null }),
    }";
    engine.register("points", points).await.unwrap();
    let balls = format!("export {{ default }} from '{ROOT}/tests/fixtures/balls.js';");
    engine.register("balls", balls).await.unwrap();
    engine
}

async fn library() -> Engine {
    prepare(Engine::new().unwrap()).await
}

async fn editor() -> Engine {
    let prelude = include_str!("../src/prelude.js");
    prepare(Engine::for_editor(prelude, Duration::from_secs(5)).unwrap()).await
}

fn values(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn camera(engine: &mut Engine, mut config: Value) -> Value {
    let lens = [
        "projection",
        "viewAngle",
        "orthoHeight",
        "frame",
        "clipping",
    ];
    let settings = config.as_object_mut().unwrap();
    let lens = lens.iter().filter_map(|key| settings.remove_entry(*key));
    let lens = engine.execute("lens", &lens.collect(), &Values::new());
    let result = engine.execute(
        "camera",
        &values(config),
        &lens.unwrap().into_iter().collect(),
    );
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
    let mut engine = library().await;
    let mut view = |inputs: Value| {
        let result = engine.execute("camera", &Values::new(), &values(inputs));
        result.unwrap()["camera"].clone()
    };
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
        "position": [0, 0, 10], "target": [0, 0, 0], "projection": lens, "viewAngle": 90, "orthoHeight": 20,
        "frame": [200, 100], "clipping": [1, 100],
    })
}

#[tokio::test]
async fn landmarks_fall_where_the_lens_puts_them() {
    let mut engine = library().await;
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
        let view = camera(&mut engine, front(lens));
        assert!(close(&view["height"], &json!(20)), "{view}");
        for &(point, position, depth, visible) in shared.iter().chain(own) {
            let seen = project(&mut engine, &view, json!(point));
            let expected = json!([position, depth, visible]);
            let found = json!([seen["screen"], seen["depth"], seen["visible"]]);
            assert!(close(&found, &expected), "{lens} {point:?}: {found}");
        }
    }
    let view = camera(&mut engine, front("Perspective"));
    let missing = project(&mut engine, &view, Value::Null);
    assert_eq!(
        json!(missing),
        json!({"screen": null, "depth": null, "visible": null})
    );
}

#[tokio::test]
async fn the_matrix_the_inverse_and_the_projection_are_one_camera() {
    let mut engine = library().await;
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
    let mut engine = library().await;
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
        let view = camera(&mut engine, config.clone());
        assert!(close(&axes(&view), &expected), "{config}: {}", axes(&view));
    }
    assert!(camera(&mut engine, json!({"position":[1,2,3],"target":[1,2,3]})).is_null());
    let unseen = project(&mut engine, &Value::Null, json!([0, 0, 0]));
    assert_eq!(unseen["depth"], Value::Null);
    for config in [
        json!({"viewAngle":0}),
        json!({"viewAngle":180}),
        json!({"projection":"Orthographic","orthoHeight":-1}),
        json!({"frame":[0,1080]}),
        json!({"clipping":[0,10]}),
        json!({"clipping":[10,10]}),
    ] {
        assert!(!camera(&mut engine, config.clone()).is_null(), "{config}");
    }
    assert!(
        engine
            .resolve("camera", &values(json!({"reach":0})))
            .is_err()
    );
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
    let mut engine = library().await;
    for (tolerance, visible) in [(0., false), (70., false), (101., true)] {
        let graph = graph(
            json!([
                {"id":"camera","kind":"camera"}, {"id":"balls","kind":"balls"},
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
    let mut engine = library().await;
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
                    {"id":"lens","kind":"lens","config":{"projection":lens}},
                    {"id":"frame","kind":"lens","config":{"projection":lens,"frame":frame}},
                    {"id":"camera","kind":"camera","config":{"position":eye}},
                    {"id":"other","kind":"camera","config":{"position":eye}},
                    {"id":"balls","kind":"balls"}, {"id":"points","kind":"points","config":{"value":points}},
                    {"id":"project","kind":"project-point"}, {"id":"free","kind":"project-point"},
                ])
            };
            let wires = [
                ["lens", "lens", "camera", "lens"],
                ["frame", "lens", "other", "lens"],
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
                [&seen["screen"], &seen["depth"]],
                [&free["screen"], &free["depth"]]
            );
            let (seen, free) = run(lift(0.), json!([1080, 1080]));
            assert_eq!(seen["visible"], json!(vec![Value::Null; ground.len()]));
            assert_eq!(seen["screen"], free["screen"]);
            let (seen, free) = run(lift(0.), json!([16, 9]));
            assert_eq!(seen, free, "{eye} {lens}");
        }
    }
}

fn part<'a>(tree: &'a Value, action: &str) -> Option<&'a Value> {
    match tree {
        Value::Object(map) => {
            let named = |key| map.get(key).is_some_and(|a: &Value| a["name"] == action);
            if named("drag") || named("press") {
                return Some(tree);
            }
            map.values().find_map(|value| part(value, action))
        }
        Value::Array(list) => list.iter().find_map(|value| part(value, action)),
        _ => None,
    }
}

fn place(face: &Value, action: &str) -> [f64; 2] {
    let inset = &part(face, action).unwrap()["style"]["inset"];
    ["left", "top"].map(|side| {
        let text = inset[side].as_str().unwrap();
        text.trim_end_matches("px").parse().unwrap()
    })
}

#[tokio::test]
async fn the_controls_follow_the_pointer_and_leave_cables_alone() {
    let engine = editor().await;
    let mut g = graph(
        json!([{"id":"c","kind":"camera"}, {"id":"p","kind":"points","config":{"value":[[900,200,-300]]}}]),
        &[],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["c".to_string()];
    let mut drag = |g: &mut Graph, action: &str, dx: f64, dy: f64| {
        live.update(g).unwrap();
        live.refresh_at(&ids, Duration::ZERO).unwrap();
        let face = look(&mut live, &ids, None).displays["c"].clone();
        assert!(face["error"].is_null(), "{face}");
        let mut patch = Values::new();
        for (begin, share) in [(true, 0.), (false, 0.3), (false, 1.)] {
            let event = json!({"gesture":"drag","x":0.5,"y":0.5,"dx":dx * share,"dy":dy * share,"begin":begin});
            let Value::Object(moved) = json!(live.ui_action("c", action, &event).unwrap()) else {
                unreachable!()
            };
            patch = moved.into_iter().collect();
            g.nodes[0].config.extend(patch.clone());
            live.update(g).unwrap();
        }
        live.refresh_at(&ids, Duration::ZERO).unwrap();
        (
            face,
            patch,
            look(&mut live, &ids, None).displays["c"].clone(),
        )
    };

    for (action, dx, dy) in [
        ("movePosition", 0.6, -1.3),
        ("moveTarget", -1.1, 0.4),
        ("raisePosition", 0., 0.7),
        ("raiseTarget", 0., -0.9),
    ] {
        let (before, patch, after) = drag(&mut g, action, dx, dy);
        assert!(!patch.is_empty());
        let ([x0, y0], [x1, y1]) = (place(&before, action), place(&after, action));
        assert!((x1 - x0 - 28. * dx).abs() < 0.3, "{action}: {x0} to {x1}");
        assert!((y1 - y0 - 28. * dy).abs() < 0.3, "{action}: {y0} to {y1}");
    }
    let (_, patch, _) = drag(&mut g, "movePosition", 40., 40.);
    let reach = patch["reach"].as_f64().unwrap();
    for axis in [0, 2] {
        let moved = patch["position"][axis].as_f64().unwrap();
        assert!(moved > 1000. && moved <= reach, "{patch:?}");
    }

    g.nodes[0]
        .config
        .extend(values(json!({"position":[1,2,8],"target":[1,2,3]})));
    let (_, patch, _) = drag(&mut g, "orbit", 0.1, 0.1);
    let mut engine = library().await;
    let view = camera(
        &mut engine,
        json!({"position":patch["position"],"target":[1,2,3]}),
    );
    let seen = project(&mut engine, &view, json!([1, 2, 4]))["screen"].clone();
    assert!(
        seen[0].as_f64() > Some(40.) && seen[1].as_f64() < Some(-20.),
        "{seen}"
    );
    g.nodes[0]
        .config
        .extend(values(json!({"position":[1,2,8]})));
    let (_, patch, _) = drag(&mut g, "orbit", -0.5, 0.);
    assert!(close(&patch["position"], &json!([6, 2, 3])), "{patch:?}");
    let (_, patch, _) = drag(&mut g, "orbit", 0., 30.);
    let eye: [f64; 3] = serde_json::from_value(patch["position"].clone()).unwrap();
    assert!(eye[1] > 6.99 && eye[0] > 1., "{eye:?}");

    g.nodes[0]
        .config
        .extend(values(json!({"position":[0,0,30000]})));
    let (_, patch, _) = drag(&mut g, "closer", 0., 0.);
    assert_eq!(patch["reach"], 50_000);
    let (_, patch, _) = drag(&mut g, "wider", 0., 0.);
    assert_eq!(patch["reach"], 500_000);
    g.nodes[0]
        .config
        .extend(values(json!({"position":[0,0,3],"reach":5})));
    let before = g.nodes[0].config.clone();
    let (_, patch, _) = drag(&mut g, "raisePosition", 0., 0.);
    assert_eq!(patch["position"], before["position"]);

    g = graph(
        serde_json::to_value(&g).unwrap()["nodes"].clone(),
        &[["p", "first", "c", "position"]],
    );
    for action in ["movePosition", "raisePosition", "orbit"] {
        let (face, patch, _) = drag(&mut g, action, 0.5, 0.5);
        assert!(patch.is_empty(), "{action}: {patch:?}");
        assert!(part(&face, action).unwrap()["drag"].is_null());
    }
}
