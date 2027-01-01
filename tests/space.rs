use crate::common::{graph, library_node, node_file};
use crate::fixture::Fixture;
use gemma::{Engine, Values};
use serde_json::{Value, json};

const POINTS: &str = "export default class {
    value = [0, 0];
    static test = 'fields value:vector2|vector3; in value; out value:vector2|vector3';
    execute(row) { return row; }
}";

const TURNED: &str = "import { transforms } from '@gemma/core';
export default class {
    by = {};
    static test = 'fields by:unknown; in by; out transform:@scene/transform.transform|@scene/transform-3d.transform';
    execute({ by }) { return { transform: transforms.from(by) }; }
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
        let made = engine
            .execute("transform", &values(config), &Values::new())
            .unwrap();
        crate::common::row(&made)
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
    engine.fixture("points", POINTS).unwrap();
    engine.fixture("turned", TURNED).unwrap();
    let mut run = |kind: &str, to: &str, points: Value, by: Value| {
        let g = graph(json!({
            "t":{"kind":"turned","values":{"by":by}},
            "points":{"kind":"points","values":{"value":points}},
            "a":{"kind":"apply-transform","values":{"kind":kind,"to":to},"inputs":{"transform":"t.transform","point":"points.value"}}
        }));
        let made = engine.compile(&g).unwrap().run().unwrap();
        made["a"]["result"].clone()
    };
    let by = json!({"position":[10,20],"rotation":90,"scale":[2,1]});
    let to = |kind: &str, points: Value| (kind.to_string(), points);
    for ((kind, points), expected) in [
        (to("Point", json!([1, 1])), json!([9, 22])),
        (to("Direction", json!([1, 1])), json!([-1, 2])),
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
    for (kind, points) in [
        ("Point", json!([1, 2, 3])),
        ("Direction", json!([-4, 0.5, 6])),
    ] {
        let there = run(kind, "To world", points.clone(), by.clone());
        close(&run(kind, "To local", there, by.clone()), points.clone());
    }
    let flat = json!({"scale":[1,0]});
    assert_eq!(
        run("Point", "To world", json!([3, 4]), flat.clone()),
        json!([3, 0])
    );
    let given = values(json!({"point":[3, 4],"transform":{"x":[1,0],"y":[0,0],"origin":[0,0]}}));
    let error = engine
        .execute("apply-transform", &values(json!({"to":"To local"})), &given)
        .unwrap_err();
    assert!(error.to_string().contains("no inverse"));
    let place = values(json!({
        "point":{"position":[1,1],"scale":[1.5,3],"opacity":0.4,"color":[1,0,0,1]},
        "transform":{"x":[0,2],"y":[-1,0],"origin":[10,20]}
    }));
    let made = engine
        .execute("apply-transform", &Values::new(), &place)
        .unwrap();
    let result = &made["result"];
    close(&result["position"], json!([9, 22, 0]));
    close(&result["rotation"], json!([0, 0, 90]));
    close(&result["scale"], json!([3, 3, 1]));
    assert_eq!(result["opacity"], json!(0.4));
    assert_eq!(result["color"], json!([1, 0, 0, 1]));
    engine
        .fixture("turned3", TURNED.replace("@scene/transform.transform|", ""))
        .unwrap();
    engine
        .fixture("points2", POINTS.replace("|vector3", ""))
        .unwrap();
    let shapes = engine
        .check(&graph(json!({
            "t":{"kind":"turned3","values":{"by":{"rotation":[0,0,0]}}},
            "points":{"kind":"points2","values":{"value":[1,2]}},
            "a":{"kind":"apply-transform","inputs":{"transform":"t.transform","point":"points.value"}}
        })))
        .unwrap();
    assert_eq!(
        json!(shapes["a"].outputs["result"]),
        json!({"type": "vector", "items": {"type": "number"}, "length": 3})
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
        crate::common::row(&engine.execute("transform", &config, &inputs).unwrap())
    };
    assert_eq!(
        run(json!([5, 6]), json!(2), "scale")["transform"],
        json!({"x":[2,0],"y":[0,2],"origin":[5,6]})
    );
    let huge = json!({"position":[1e308,0],"pivot":[1e308,0]});
    let out = engine
        .execute("transform", &values(huge), &Values::new())
        .unwrap_err();
    assert!(out.to_string().contains("too large"));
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
        .fixture(
            "matrices",
            r#"import { transforms } from "@gemma/core";
        import { spaces } from "@gemma/core/internal.ts";
        export default class {
        static test = 'out matrix:number[] rest:number[] turn:@scene/transform-3d.transform flat:vector3 mixed:vector3[]';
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
        .unwrap();
    let out = engine
        .execute("matrices", &Values::new(), &Values::new())
        .unwrap();
    let out = crate::common::row(&out);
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
    engine.fixture("outline", code).unwrap();
    let given = values(json!({"transform":{"x":[1,0],"y":[0,1],"origin":[5,0]}}));
    let out = &engine.execute("outline", &Values::new(), &given).unwrap()["path"];
    assert_eq!(*out, json!([[5, 0, 0], [6, 0, 0], [6, 1, 0]]));
}

#[tokio::test]
async fn places_turn_the_short_way_to_the_nearest_target() {
    let mut engine = library(&["look-at"]).await;
    let mut run = |inputs: Value| {
        let out = engine.execute("look-at", &Values::new(), &values(inputs));
        out.unwrap()["transform"].clone()
    };
    let own = |degrees: f64, size: f64| {
        let (sine, cosine) = degrees.to_radians().sin_cos();
        json!({"x":[size * cosine, size * sine],"y":[-size * sine, size * cosine],"origin":[0,0]})
    };
    let half = run(json!({"place": own(170., 2.), "target": [0, -5], "strength": 0.5}));
    close(&half, own(220., 2.));
    let nearest = run(json!({"place": own(30., 1.), "target": [[-50, 0], null, [0, -4]]}));
    close(&nearest["x"], json!([0, -1]));
    let aimed = run(json!({"place": [2, 3, 4], "target": {"position": [8, 3, 4]}}));
    close(&aimed["z"], json!([1, 0, 0]));
}

#[tokio::test]
async fn the_corners_of_a_window_are_the_corners_of_its_picture() {
    let mut engine = library(&[]).await;
    let window = format!(
        "export {{ default }} from {:?};",
        node_file("window-camera")
    );
    engine.register("window-camera", window).await.unwrap();
    let seen = format!(
        "import {{ project, viewOf }} from {:?};
        export default class {{
            static test = 'in camera:unknown corners:unknown; out at:unknown';
            execute({{ camera, corners }}) {{ return {{ at: corners.map(corner => project(viewOf(camera), corner).position) }}; }}
        }};",
        concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/scene/view.ts")
    );
    engine.fixture("seen", seen).unwrap();
    let screen = json!({"x":[0,0,1],"y":[0,1,0],"z":[-1,0,0],"origin":[800,0,800]});
    let given = json!({"screen": screen, "eye": [-300, 260, 1420], "size": [1600, 900]});
    let out = engine.execute("window-camera", &Values::new(), &values(given));
    let camera = &out.unwrap()["camera"];
    let corners = json!([
        [800, 450, 0],
        [800, 450, 1600],
        [800, -450, 1600],
        [800, -450, 0]
    ]);
    let given = json!({"camera": camera, "corners": corners});
    let out = engine.execute("seen", &Values::new(), &values(given));
    let [w, h] = [0, 1].map(|i| camera["frame"][i].as_f64().unwrap());
    close(
        &out.unwrap()["at"],
        json!([[0., 0.], [w, 0.], [w, h], [0., h]]),
    );
}

#[tokio::test]
async fn turning_by_hand_keeps_the_last_turn_until_reset() {
    let engine = library(&["turn-by-hand"]).await;
    let mut hand = crate::hand::Hand::new(engine, graph(json!({"h":{"kind":"turn-by-hand"}})));
    let start = json!([42, 90, 217]);
    hand.set(json!({"initial":start,"pressed":true,"position":[100,100]}));
    assert_eq!(hand.output("rotation"), &start);
    hand.set(json!({"position":[250,100]}));
    let held = hand.output("rotation").clone();
    assert_ne!(held, start);
    assert_eq!(hand.saved("initial"), &start);
    hand.set(json!({"pressed":false,"position":[0,0]}));
    hand.set(json!({"pressed":true,"position":[-50,20]}));
    assert_eq!(hand.output("rotation"), &held);
    hand.set(json!({"reset":true}));
    assert_eq!(hand.output("rotation"), &start);
    hand.set(json!({"pressed":false,"reset":false}));
    hand.pull(0, &[[20., 0.], [40., 0.]]);
    let turned = hand.output("rotation").clone();
    assert_ne!(turned, start);
    assert_eq!(hand.saved("initial"), &turned);
    hand.set(json!({"pressed":true}));
    hand.set(json!({"position":[20,20]}));
    assert_ne!(hand.output("rotation"), &turned);
    hand.set(json!({"reset":true}));
    assert_eq!(hand.output("rotation"), &turned);
}
