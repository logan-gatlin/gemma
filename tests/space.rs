use crate::common::{graph, library_node, node_file};
use gemma::{Engine, Values};
use serde_json::{Value, json};

const POINTS: &str = "export default {
    settings: { value: setting(any(), [0, 0]) },
    outputs: ({ value }) => ({ value: !value.length ? array(vector(2), 0)
        : value[0].length ? array(vector(value[0].length), value.length) : vector(value.length) }),
    execute: ({ value }) => ({ value: value }),
}";

const TURNED: &str = "import { transform, transforms, setting, any } from '@gemma/core';
export default {
    settings: { by: setting(any(), {}) },
    outputs: ({ by }) => ({ transform: transform(Array.isArray(by.rotation) ? 3 : 2) }),
    execute: ({ by }) => ({ transform: transforms.from(by) }),
}";

async fn library(kinds: &[&str]) -> Engine {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.ts"),
        std::time::Duration::from_secs(5),
    )
    .unwrap();
    for name in kinds {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
}

fn values(data: Value) -> Values {
    serde_json::from_value(data).unwrap()
}

fn numbers(value: &Value) -> Vec<f64> {
    match value {
        Value::Array(items) => items.iter().flat_map(numbers).collect(),
        Value::Object(fields) => {
            let sorted: std::collections::BTreeMap<_, _> = fields.iter().collect();
            sorted.into_values().flat_map(numbers).collect()
        }
        _ => vec![value.as_f64().unwrap_or_else(|| panic!("{value}"))],
    }
}

#[track_caller]
fn close(found: &Value, expected: Value) {
    let (a, b) = (numbers(found), numbers(&expected));
    assert_eq!(a.len(), b.len(), "{found} is not {expected}");
    let near = |(a, b): (&f64, &f64)| (a - b).abs() <= 1e-9 * b.abs().max(1.);
    assert!(a.iter().zip(&b).all(near), "{found} is not {expected}");
}

type Matrix = [[f64; 3]; 3];
fn times(a: Matrix, b: Matrix) -> Matrix {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}
fn euler([x, y, z]: [f64; 3]) -> Matrix {
    let turn = |degrees: f64| degrees.to_radians().sin_cos();
    let ((a, b), (c, d), (e, f)) = (turn(x), turn(y), turn(z));
    let about_x = [[1., 0., 0.], [0., b, -a], [0., a, b]];
    let about_y = [[d, 0., c], [0., 1., 0.], [-c, 0., d]];
    let about_z = [[f, -e, 0.], [e, f, 0.], [0., 0., 1.]];
    times(about_z, times(about_y, about_x))
}
fn apply(m: Matrix, v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|j| m[i][j] * v[j]).sum())
}

#[tokio::test]
async fn a_transform_scales_then_turns_about_its_pivot_then_moves() {
    let mut engine = library(&["transform"]).await;
    let mut run = |config: Value| {
        engine
            .execute("transform", &values(config), &Values::new())
            .unwrap()
    };
    let rest = run(json!({}));
    assert_eq!(
        rest["transform"],
        json!({"x":[1,0],"y":[0,1],"origin":[0,0]})
    );
    assert_eq!(rest["position"], json!([0, 0]));
    let turned = run(json!({"position":[3,1],"rotation":90,"scale":[2,3]}));
    assert_eq!(
        turned["transform"],
        json!({"x":[0,2],"y":[-3,0],"origin":[3,1]})
    );
    assert_eq!(
        run(json!({"rotation":-270})),
        run(json!({"rotation":90 + 3600}))
    );
    for (rotation, scale) in [(0., 1.), (90., 2.), (33., -1.5), (180., 0.)] {
        let out =
            run(json!({"position":[5,7],"rotation":rotation,"scale":[scale,scale],"pivot":[2,1]}));
        assert_eq!(out["position"], json!([7, 8]));
        let t = numbers(&out["transform"]);
        close(
            &json!([t[0] + 2. * t[2] + t[4], t[1] + 2. * t[3] + t[5]]),
            json!([7, 8]),
        );
    }
    let out = run(json!({"position":[1,2],"rotation":90,"scale":[2,1],"pivot":[1,0]}));
    assert_eq!(out["transform"]["origin"], json!([2, 0]));
}

#[tokio::test]
async fn a_solid_transform_scales_then_turns_about_its_pivot_then_moves() {
    let mut engine = library(&["transform-3d"]).await;
    let solid =
        json!({"position":[1,2,3],"rotation":[30,40,50],"scale":[2,-3,0.5],"pivot":[1,1,2]});
    let out = engine
        .execute("transform-3d", &values(solid), &Values::new())
        .unwrap();
    let m = euler([30., 40., 50.]);
    let column = |j: usize, k: f64| [m[0][j] * k, m[1][j] * k, m[2][j] * k];
    let held = apply(m, [2., -3., 1.]);
    close(
        &out["transform"],
        json!({"x":column(0,2.),"y":column(1,-3.),"z":column(2,0.5),
            "origin":[2. - held[0],3. - held[1],5. - held[2]]}),
    );
    assert_eq!(out["position"], json!([2, 3, 5]));
}

#[tokio::test]
async fn points_directions_and_normals_go_through_a_transform_and_back() {
    let mut engine = library(&["apply-transform"]).await;
    engine.register("points", POINTS).await.unwrap();
    engine.register("turned", TURNED).await.unwrap();
    let mut run = |kind: &str, to: &str, points: Value, by: Value| {
        let g = graph(json!({
            "t":{"kind":"turned","settings":{"by":by}},
            "points":{"kind":"points","settings":{"value":points}},
            "a":{"kind":"apply-transform","settings":{"kind":kind,"to":to},"inputs":{"transform":"t.transform","point":"points.value"}}
        }));
        engine.compile(&g).unwrap().run().unwrap()["a"]["result"].clone()
    };
    let by = json!({"position":[10,20],"rotation":90,"scale":[2,1]});
    let to = |kind: &str, points: Value| (kind.to_string(), points);
    for ((kind, points), expected) in [
        (to("Point", json!([1, 1])), json!([9, 22])),
        (to("Direction", json!([1, 1])), json!([-1, 2])),
        (
            to("Point", json!([[0, 0], [1, 0], [0, 1]])),
            json!([[10, 20], [10, 22], [9, 20]]),
        ),
        (to("Point", json!([1, 1, 5])), json!([9, 22, 5])),
        (to("Normal", json!([0, 7])), json!([-1, 0])),
        (to("Normal", json!([0, 0])), json!([0, 0])),
    ] {
        assert_eq!(
            run(&kind, "To world", points, by.clone()),
            expected,
            "{kind}"
        );
    }
    let by = json!({"position":[1,2,3],"rotation":[20,-50,110],"scale":[3,-0.5,1],"pivot":[0,1,0]});
    let along = numbers(&run("Direction", "To world", json!([1, 2, 0]), by.clone()));
    let out = numbers(&run("Normal", "To world", json!([2, -1, 0]), by.clone()));
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    assert!(dot(&along, &out).abs() < 1e-12);
    assert!((dot(&out, &out) - 1.).abs() < 1e-12);
    let points = json!([[1, 2, 3], [-4, 0.5, 6]]);
    for kind in ["Point", "Direction"] {
        let there = run(kind, "To world", points.clone(), by.clone());
        close(&run(kind, "To local", there, by.clone()), points.clone());
    }
    let flat = json!({"scale":[1,0]});
    assert_eq!(
        run("Point", "To world", json!([3, 4]), flat.clone()),
        json!([3, 0])
    );
    assert_eq!(run("Point", "To local", json!([3, 4]), flat), Value::Null);
    let shapes = engine
        .check(&graph(json!({
            "t":{"kind":"turned","settings":{"by":{"rotation":[0,0,0]}}},
            "points":{"kind":"points","settings":{"value":[[1,2],[3,4]]}},
            "a":{"kind":"apply-transform","inputs":{"transform":"t.transform","point":"points.value"}}
        })))
        .unwrap();
    assert_eq!(
        json!(shapes["a"].outputs["result"]),
        json!({"type": "array", "items": {"type": "vector", "items": {"type": "number"}, "length": 3}, "length": 2})
    );
}

#[tokio::test]
async fn parent_follows_only_what_its_switches_choose() {
    let mut engine = library(&["parent"]).await;
    let axes = |x: [f64; 2], y: [f64; 2], origin: [f64; 2]| json!({"x":x,"y":y,"origin":origin});
    let given = values(json!({
        "parent":axes([0.,2.],[-3.,0.],[1.,0.]),
        "child":axes([1.,0.],[0.,0.5],[1.,0.])
    }));
    let mut run =
        |config| engine.execute("parent", &values(config), &given).unwrap()["transform"].clone();
    let at = [1., 2.];
    close(&run(json!({})), axes([0., 2.], [-1.5, 0.], at));
    close(
        &run(json!({"rotation":false,"scale":false})),
        axes([1., 0.], [0., 0.5], at),
    );
    close(&run(json!({"scale":false})), axes([0., 1.], [-0.5, 0.], at));
    close(
        &run(json!({"rotation":false})),
        axes([2., 0.], [0., 1.5], at),
    );
    close(
        &run(json!({"position":false,"rotation":false,"scale":false})),
        axes([1., 0.], [0., 0.5], [1., 0.]),
    );
}

#[tokio::test]
async fn cables_drive_whole_vectors_and_even_scales() {
    let mut engine = library(&["transform"]).await;
    let config = values(json!({"position":[1,2],"scale":[3,4]}));
    let mut run = |value: Value, scale: Value, port: &str| {
        let inputs = values(json!({"position":value,port:scale}));
        engine.execute("transform", &config, &inputs).unwrap()
    };
    assert_eq!(
        run(json!([5, 6]), json!(2), "scale")["transform"],
        json!({"x":[2,0],"y":[0,2],"origin":[5,6]})
    );
    for port in ["rotation", "scale", "pivot"] {
        let out = run(json!([5, 6]), Value::Null, port);
        assert_eq!(out["transform"], Value::Null, "{port}");
        assert_eq!(out["position"], Value::Null, "{port}");
    }
    let huge = json!({"position":[1e308,0],"pivot":[1e308,0]});
    let out = engine
        .execute("transform", &values(huge), &Values::new())
        .unwrap();
    assert_eq!(out["transform"], Value::Null);
}

#[tokio::test]
async fn cables_drive_the_angles_of_a_solid_transform() {
    let mut engine = library(&["transform-3d"]).await;
    let inputs = values(json!({"rotation":[90,2,0],"scale":2}));
    let out = engine
        .execute("transform-3d", &Values::new(), &inputs)
        .unwrap();
    let m = euler([90., 2., 0.]);
    close(
        &out["transform"]["y"],
        json!([2. * m[0][1], 2. * m[1][1], 2. * m[2][1]]),
    );
}

#[tokio::test]
async fn nodes_can_use_the_same_arithmetic() {
    let mut engine = library(&[]).await;
    engine
        .register(
            "matrices",
            r#"import { array, transform, transforms, vector } from "@gemma/core";
        import { spaces } from "@gemma/core/internal.ts";
        export default {
        outputs: { matrix: vector(16), rest: vector(16), turn: transform(3), flat: vector(3), mixed: array(vector(3)) },
        execute() {
          const t = transforms.from({ position: [1, 2, 3], rotation: [10, 20, 30], scale: [2, 3, 4] });
          const both = transforms.join(t, transforms.inverse(t));
          return { matrix: spaces.matrix(t), rest: spaces.matrix(both), turn: spaces.rotation(t),
            flat: spaces.point(transforms.from({ position: [1, 2] }), [1, 1, 1]),
            mixed: [
              { position: [1, 2, 3] },
              { rotation: [0, 0, 0], scale: [2, 3] },
              { scale: [2, 3, 4], rotation: 90 },
              { pivot: [1, 1, 2], scale: 2 },
            ].map(settings => spaces.point(transforms.from(settings), [1, 1, 1])) };
        }
    }"#,
        )
        .await
        .unwrap();
    let out = engine
        .execute("matrices", &Values::new(), &Values::new())
        .unwrap();
    let m = euler([10., 20., 30.]);
    let mut expected = vec![];
    for (j, k) in [2., 3., 4.].into_iter().enumerate() {
        expected.extend([m[0][j] * k, m[1][j] * k, m[2][j] * k, 0.]);
    }
    expected.extend([1., 2., 3., 1.]);
    close(&out["matrix"], json!(expected));
    let one: Vec<_> = (0..16).map(|i| f64::from(i % 5 == 0)).collect();
    close(&out["rest"], json!(one));
    close(&out["turn"]["y"], json!([m[0][1], m[1][1], m[2][1]]));
    assert_eq!(out["flat"], json!([2, 3, 1]));
    assert_eq!(
        out["mixed"],
        json!([[2, 3, 4], [2, 3, 1], [-3, 2, 4], [1, 1, 0]])
    );

    let code = include_str!("fixtures/outline.js");
    engine.register("outline", code).await.unwrap();
    let given = values(json!({"transform":{"x":[1,0],"y":[0,1],"origin":[5,0]}}));
    let out = &engine.execute("outline", &Values::new(), &given).unwrap()["path"];
    assert_eq!(*out, json!([[5, 0, 0], [6, 0, 0], [6, 1, 0]]));
}

#[tokio::test]
async fn places_turn_the_short_way_to_the_nearest_target() {
    let mut engine = library(&["look-at"]).await;
    let mut run = |inputs: Value| {
        let out = engine.execute("look-at", &Values::new(), &values(inputs));
        out.unwrap()["transforms"].clone()
    };
    for (target, side) in [
        ([7., 1.], [1., 0.]),
        ([2., 9.], [0., 1.]),
        ([-3., 1.], [-1., 0.]),
    ] {
        let faced = run(json!({"places": [[2, 1]], "target": target}));
        close(&faced[0]["x"], json!(side));
    }
    let own = |degrees: f64, size: f64| {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        json!({"x":[size * cosine, size * sine],"y":[-size * sine, size * cosine],"origin":[0,0]})
    };
    let half = run(json!({"places": [own(170., 2.)], "target": [0, -5], "amount": 0.5}));
    close(&half[0], own(220., 2.));

    let ahead = run(json!({"places": [[1, 2, 3]], "target": [1, 2, 8]}));
    let still = json!({"x":[1,0,0],"y":[0,1,0],"z":[0,0,1],"origin":[1,2,3]});
    close(&ahead[0], still);
    let above = run(json!({"places": [[1, 2, 3]], "target": [1, 9, 3]}));
    let raised = json!({"x":[1,0,0],"y":[0,0,-1],"z":[0,1,0],"origin":[1,2,3]});
    close(&above[0], raised);

    let places = json!([own(30., 1.), null, own(90., 1.), null]);
    let nearest = run(json!({"places": places, "target": [[-50, 0], [0, -4]]}));
    close(&nearest[0]["x"], json!([0, -1]));
    assert_eq!(nearest[1], Value::Null);
    let alone = run(json!({"places": places, "target": []}));
    close(&alone[0], own(30., 1.));
    close(&alone[2], own(90., 1.));
    let missing = run(json!({"places": places, "target": null}));
    assert_eq!(missing, Value::Null);
}

const VISITOR: &str = "import { objects, object } from '@gemma/scene';
import { transform, transforms, vector } from '@gemma/core';
const eyes = [[0, 0, 1000], [620, 260, 800], [-900, -40, 2500], null];
const placement = transforms.from({ position: [200, 50, -100], rotation: [0, 90, 0] });
const side = transforms.from({ position: [800, 0, 800], rotation: [0, -90, 0] });
const box = objects.from({ geometry: [{ position: [0, 0, 0] }], placement });
export default {
    outputs: { eye: vector(3), box: object(), side: transform(3) },
    execute: () => ({ eye: eyes[performance.now() / 1000], box, side }),
}";

#[tokio::test]
async fn a_window_keeps_what_lies_on_the_glass_and_moves_what_lies_behind_it() {
    let mut engine = library(&[]).await;
    let window = format!("export {{ default }} from {:?};", node_file("window"));
    engine.register("window", window).await.unwrap();
    engine.register("visitor", VISITOR).await.unwrap();
    let mut graph = graph(json!({
        "visitor": {"kind": "visitor"},
        "ahead": {"kind": "window", "inputs": {"object0": "visitor.box", "eye": "visitor.eye"}},
        "side": {"kind": "window", "inputs": {
            "object0": "visitor.box", "eye": "visitor.eye", "screen": "visitor.side",
        }},
    }));
    graph.ticks = 1;
    let mut plan = engine.compile(&graph).unwrap();
    let corners =
        (0..8).map(|i| [i & 1, i >> 1 & 1, i >> 2].map(|side| 200. * f64::from(side) - 100.));
    let corners = Vec::from_iter(corners);
    let place = |out: &Values, [dx, dy, dz]: [f64; 3]| {
        let camera = &out["camera"];
        assert_eq!(camera["frame"], json!([1920, 1080]));
        let row = |value: &Value| -> [f64; 3] { numbers(value).try_into().unwrap() };
        let placement = &out["objects"][0]["placement"];
        let [x, y, z, origin] = ["x", "y", "z", "origin"].map(|key| row(&placement[key]));
        let [from, target] = ["position", "target"].map(|key| row(&camera[key]));
        let distance = (0..3)
            .map(|k| (from[k] - target[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        let back: [f64; 3] = std::array::from_fn(|k| (from[k] - target[k]) / distance);
        let at = [0, 1, 2].map(|k| origin[k] - dz * x[k] + dy * y[k] + dx * z[k] - from[k]);
        let depth = -(0..3).map(|k| back[k] * at[k]).sum::<f64>();
        let near = 540. / (camera["angle"].as_f64().unwrap().to_radians() / 2.).tan();
        [
            near * (back[2] * at[0] - back[0] * at[2]) / depth,
            near * at[1] / depth,
        ]
    };
    for [ex, ey, ez] in [
        [0., 0., 1000.],
        [620., 260., 800.],
        [-900., -40., 2500.],
        [-900., -40., 2500.],
    ] {
        let out = plan.run().unwrap();
        for [dx, dy, dz] in corners.iter().copied() {
            let [x, y, z] = [200. + dx, 50. + dy, -100. + dz];
            let pierced = |[ex, ey, ez]: [f64; 3], [x, y, z]: [f64; 3]| {
                [x * ez - z * ex, y * ez - z * ey].map(|n| 1.2 * n / (ez - z))
            };
            let ahead = pierced([ex, ey, ez], [x, y, z]);
            close(&json!(place(&out["ahead"], [dx, dy, dz])), json!(ahead));
            let side = pierced([ez - 800., ey, 800. - ex], [z - 800., y, 800. - x]);
            close(&json!(place(&out["side"], [dx, dy, dz])), json!(side));
        }
    }
}
