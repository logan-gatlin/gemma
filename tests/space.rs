mod common;
use common::library_node;
use gemma::{Engine, Graph, LiveGraph, Values};
use serde_json::{Value, json};

const NODES: [&str; 4] = ["transform", "transform-3d", "parent", "apply-transform"];

const POINTS: &str = "export default {
    config: { value: [0, 0] }, validate: { value: Array.isArray },
    outputs: ({ config: { value } }) => ({ value: !value.length ? array(vector(2), 0)
        : value[0].length ? array(vector(value[0].length), value.length) : vector(value.length) }),
    execute: ({ config }) => ({ value: config.value }),
}";

async fn library() -> Engine {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.js"),
        std::time::Duration::from_secs(5),
    )
    .unwrap();
    for name in NODES.iter().chain(&["fixed", "number"]) {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine.register("points", POINTS).await.unwrap();
    engine
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    let end = |text: &str| {
        let (node, port) = text.split_once(':').unwrap();
        json!({"node":node,"port":port})
    };
    let wires: Vec<_> = wires
        .iter()
        .map(|&(from, to)| json!({"from":end(from),"to":end(to)}))
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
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
    let mut engine = library().await;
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
async fn a_child_rides_on_its_parent_and_world_settings_keep_their_heading() {
    let mut engine = library().await;
    let parent = json!({"position":[3,1],"rotation":90,"scale":[2,2]});
    let mut run = |config: Value, parents: &[Value]| {
        let mut nodes = vec![json!({"id":"child","kind":"transform","config":config})];
        let mut wires = vec![];
        let ids: Vec<_> = (0..parents.len()).map(|i| format!("p{i}")).collect();
        for (i, config) in parents.iter().enumerate() {
            nodes.push(json!({"id":ids[i],"kind":"transform","config":config}));
            let child = if i == 0 { "child" } else { &ids[i - 1] };
            wires.push((format!("{}:transform", ids[i]), format!("{child}:parent")));
        }
        let wires: Vec<_> = wires.iter().map(|(a, b)| (&**a, &**b)).collect();
        engine
            .compile(&graph(json!(nodes), &wires))
            .unwrap()
            .run()
            .unwrap()["child"]
            .clone()
    };
    let child = |space: &str| json!({"position":[2,0],"rotation":30,"pivot":[1,0],"space":space});
    let local = run(child("Local"), std::slice::from_ref(&parent));
    close(&local["position"], json!([3, 7]));
    let (s, c) = 120f64.to_radians().sin_cos();
    close(&local["transform"]["x"], json!([2. * c, 2. * s]));
    let world = run(child("World"), std::slice::from_ref(&parent));
    assert_eq!(world["position"], json!([6, 1]));
    close(&world["transform"]["x"], json!([2. * c, 2. * s]));
    let wide = json!({"rotation":90,"scale":[3,1]});
    let turn = |space: &str| json!({"rotation":90,"space":space});
    let local = run(turn("Local"), std::slice::from_ref(&wide));
    assert_eq!(local["transform"]["x"], json!([-1, 0]));
    let world = run(turn("World"), std::slice::from_ref(&wide));
    assert_eq!(world["transform"]["x"], json!([-3, 0]));
    for parents in [vec![], vec![json!({"position":[-4,2.5]})]] {
        assert_eq!(run(child("Local"), &parents), run(child("World"), &parents));
    }
    let arm = json!({"position":[2,0],"rotation":90});
    let chain = run(
        arm.clone(),
        &[arm.clone(), arm.clone(), json!({"position":[1,1]})],
    );
    assert_eq!(
        chain["transform"],
        json!({"x":[0,-1],"y":[1,0],"origin":[1,3]})
    );
}

#[tokio::test]
async fn flat_and_solid_transforms_mix_and_a_solid_parent_makes_solid_children() {
    let mut engine = library().await;
    let g = graph(
        json!([
            {"id":"room","kind":"transform-3d","config":{"position":[1,1,0],"rotation":[0,90,0]}},
            {"id":"flat","kind":"transform","config":{"position":[2,0]}},
            {"id":"plane","kind":"transform","config":{"position":[0,5],"rotation":90}},
            {"id":"solid","kind":"transform-3d","config":{"position":[2,0,3],"space":"World"}},
            {"id":"far","kind":"apply-transform","config":{"points":[0,1,0]}}
        ]),
        &[
            ("room:transform", "flat:parent"),
            ("plane:transform", "solid:parent"),
            ("flat:transform", "far:transform"),
        ],
    );
    let shapes = engine.check(&g).unwrap();
    for (node, length) in [("flat", 3), ("plane", 2), ("solid", 3)] {
        assert_eq!(
            json!(shapes[node].outputs["position"])["length"],
            length,
            "{node}"
        );
    }
    let out = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(out["flat"]["position"], json!([1, 1, -2]));
    assert_eq!(out["flat"]["transform"]["z"], json!([1, 0, 0]));
    assert_eq!(out["solid"]["position"], json!([2, 5, 3]));
    assert_eq!(out["solid"]["transform"]["x"], json!([0, 1, 0]));
    assert_eq!(out["far"]["value"], json!([1, 2, -2]));
}

#[tokio::test]
async fn points_directions_and_normals_go_through_a_transform_and_back() {
    let mut engine = library().await;
    let mut run = |kind: &str, to: &str, points: Value, by: Value| {
        let solid = by["rotation"].is_array();
        let node = if solid { "transform-3d" } else { "transform" };
        let g = graph(
            json!([
                {"id":"t","kind":node,"config":by},
                {"id":"points","kind":"points","config":{"value":points}},
                {"id":"a","kind":"apply-transform","config":{"kind":kind,"to":to}}
            ]),
            &[("t:transform", "a:transform"), ("points:value", "a:points")],
        );
        engine.compile(&g).unwrap().run().unwrap()["a"]["value"].clone()
    };
    let by = json!({"position":[10,20],"rotation":90,"scale":[2,1]});
    let to = |kind: &str, points: Value| (kind.to_string(), points);
    for ((kind, points), expected) in [
        (to("Points", json!([1, 1])), json!([9, 22])),
        (to("Directions", json!([1, 1])), json!([-1, 2])),
        (
            to("Points", json!([[0, 0], [1, 0], [0, 1]])),
            json!([[10, 20], [10, 22], [9, 20]]),
        ),
        (to("Points", json!([])), json!([])),
        (to("Points", json!([1, 1, 5])), json!([9, 22, 5])),
        (to("Normals", json!([0, 7])), json!([-1, 0])),
        (to("Normals", json!([0, 0])), json!([0, 0])),
    ] {
        assert_eq!(run(&kind, "World", points, by.clone()), expected, "{kind}");
    }
    let by = json!({"position":[1,2,3],"rotation":[20,-50,110],"scale":[3,-0.5,1],"pivot":[0,1,0]});
    let along = numbers(&run("Directions", "World", json!([1, 2, 0]), by.clone()));
    let out = numbers(&run("Normals", "World", json!([2, -1, 0]), by.clone()));
    let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(a, b)| a * b).sum() };
    assert!(dot(&along, &out).abs() < 1e-12);
    assert!((dot(&out, &out) - 1.).abs() < 1e-12);
    let points = json!([[1, 2, 3], [-4, 0.5, 6]]);
    for kind in ["Points", "Directions"] {
        let there = run(kind, "World", points.clone(), by.clone());
        close(&run(kind, "Local", there, by.clone()), points.clone());
    }
    let flat = json!({"scale":[1,0]});
    assert_eq!(
        run("Points", "World", json!([3, 4]), flat.clone()),
        json!([3, 0])
    );
    assert_eq!(run("Points", "Local", json!([3, 4]), flat), Value::Null);
    let shapes = engine
        .check(&graph(
            json!([
                {"id":"t","kind":"transform-3d"},
                {"id":"points","kind":"points","config":{"value":[[1,2],[3,4]]}},
                {"id":"a","kind":"apply-transform"}
            ]),
            &[("t:transform", "a:transform"), ("points:value", "a:points")],
        ))
        .unwrap();
    assert_eq!(
        json!(shapes["a"].outputs["value"]),
        json!({"items":{"items":"number","length":3},"length":2})
    );
}

#[tokio::test]
async fn parent_follows_only_what_its_switches_choose() {
    let mut engine = library().await;
    let mut run = |config: Value| {
        let g = graph(
            json!([
                {"id":"wheel","kind":"transform","config":{"position":[1,0],"rotation":90,"scale":[2,3]}},
                {"id":"cabin","kind":"transform","config":{"position":[1,0],"scale":[1,0.5]}},
                {"id":"held","kind":"parent","config":config}
            ]),
            &[
                ("wheel:transform", "held:parent"),
                ("cabin:transform", "held:child"),
            ],
        );
        engine.compile(&g).unwrap().run().unwrap()["held"]["transform"].clone()
    };
    let axes = |x: [f64; 2], y: [f64; 2], origin: [f64; 2]| json!({"x":x,"y":y,"origin":origin});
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
async fn cables_drive_whole_vectors_single_axes_and_even_scales() {
    let mut engine = library().await;
    let nodes = |extra: Value| {
        let mut nodes = json!([
            {"id":"t","kind":"transform","config":{"position":[1,2],"scale":[3,4]}},
            {"id":"solid","kind":"transform-3d","config":{"rotation":[90,0,0]}},
            {"id":"n","kind":"number","config":{"value":2}}
        ]);
        nodes.as_array_mut().unwrap().push(extra);
        nodes
    };
    let nothing = json!({"id":"none","kind":"fixed","config":{"value":null}});
    let g = graph(
        nodes(json!({"id":"xy","kind":"points","config":{"value":[5,6]}})),
        &[
            ("xy:value", "t:position"),
            ("n:value", "t:scale"),
            ("n:value", "solid:rotation.y"),
            ("n:value", "solid:scale"),
        ],
    );
    let out = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(
        out["t"]["transform"],
        json!({"x":[2,0],"y":[0,2],"origin":[5,6]})
    );
    let m = euler([90., 2., 0.]);
    close(
        &out["solid"]["transform"]["y"],
        json!([2. * m[0][1], 2. * m[1][1], 2. * m[2][1]]),
    );
    for port in ["parent", "position", "rotation", "scale", "pivot"] {
        let to = format!("t:{port}");
        let g = graph(nodes(nothing.clone()), &[("none:value", &to)]);
        let out = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(out["t"]["transform"], Value::Null, "{port}");
        assert_eq!(out["t"]["position"], Value::Null, "{port}");
    }
    let huge = json!({"position":[1e308,0],"pivot":[1e308,0]});
    let out = engine
        .execute("transform", &values(huge), &Values::new())
        .unwrap();
    assert_eq!(out["transform"], Value::Null);
}

#[tokio::test]
async fn settings_survive_saving_and_wrong_ones_are_refused() {
    let mut engine = library().await;
    let settings = [
        (
            "transform",
            json!({"position":[1.25,-3],"rotation":725.5,"scale":[-1,0.001],"pivot":[0.5,0],"space":"World","square":0.5}),
        ),
        (
            "transform-3d",
            json!({"position":[1,2,3],"rotation":[-190,45,0.5],"scale":[1,2,3],"pivot":[0,0,1],"space":"World","square":5}),
        ),
        (
            "parent",
            json!({"position":false,"rotation":true,"scale":false}),
        ),
        (
            "apply-transform",
            json!({"kind":"Normals","to":"Local","points":[1,2,3]}),
        ),
    ];
    for (kind, config) in settings {
        let saved =
            serde_json::to_string(&graph(json!([{"id":"n","kind":kind,"config":config}]), &[]))
                .unwrap();
        let opened: Graph = serde_json::from_str(&saved).unwrap();
        assert_eq!(json!(opened.nodes[0].config), config, "{kind}");
        engine.check(&opened).unwrap();
        let defaults = engine.config(kind).unwrap();
        for key in config.as_object().unwrap().keys() {
            assert!(defaults.contains_key(key), "{kind} {key}");
        }
    }
    for (kind, config) in [
        ("transform", json!({"space":"Sideways"})),
        ("transform", json!({"square":3})),
        ("transform", json!({"position":[1,2,3]})),
        ("transform-3d", json!({"rotation":90})),
        ("parent", json!({"scale":1})),
        ("apply-transform", json!({"kind":"Planes"})),
        ("apply-transform", json!({"points":[[1,2,3]]})),
    ] {
        let g = graph(json!([{"id":"n","kind":kind,"config":config}]), &[]);
        assert!(engine.check(&g).is_err(), "{kind} {config}");
    }
}

#[tokio::test]
async fn transformed_points_feed_directly_into_the_camera() {
    let mut engine = library().await;
    for name in ["camera", "lens", "project"] {
        engine.register(name, library_node(name)).await.unwrap();
    }
    let g = graph(
        json!([
            {"id":"local","kind":"points","config":{"value":[[-2,1,0],[3,-9,0],[0,-3,5]]}},
            {"id":"pose","kind":"transform-3d","config":{"rotation":[0,0,90],"position":[1,2,0]}},
            {"id":"world","kind":"apply-transform"},
            {"id":"lens","kind":"lens","config":{"angle":90,"frame":[200,100]}},
            {"id":"view","kind":"camera","config":{"eye":[0,0,10],"target":[0,0,0]}},
            {"id":"screen","kind":"project"}
        ]),
        &[
            ("local:value", "world:points"),
            ("pose:transform", "world:transform"),
            ("world:value", "screen:points"),
            ("lens:lens", "view:lens"),
            ("view:camera", "screen:camera"),
        ],
    );
    let out = engine.compile(&g).unwrap().run().unwrap();
    close(
        &out["world"]["value"],
        json!([[0, 0, 0], [10, 5, 0], [4, 2, 5]]),
    );
    let screen = &out["screen"];
    close(
        &screen["position"],
        json!([[100, 50], [150, 25], [140, 30]]),
    );
    close(&screen["depth"], json!([10, 10, 5]));
    assert_eq!(screen["visible"], json!([true, true, true]));
}

#[tokio::test]
async fn nodes_can_use_the_same_arithmetic() {
    let mut engine = library().await;
    engine
        .register(
            "matrices",
            r#"import { array, transform, transforms, vector } from "@gemma/core";
        export default {
        inputs: { t: transform(3) },
        outputs: { matrix: vector(16), rest: vector(16), turn: transform(3), flat: vector(3), mixed: array(vector(3)) },
        execute({ inputs: { t } }) {
          const both = transforms.join(t, transforms.inverse(t));
          return { matrix: transforms.matrix(t), rest: transforms.matrix(both), turn: transforms.rotation(t),
            flat: transforms.point(transforms.from({ position: [1, 2] }), [1, 1, 1]),
            mixed: [
              { position: [1, 2, 3] },
              { rotation: [0, 0, 0], scale: [2, 3] },
              { scale: [2, 3, 4], rotation: 90 },
              { pivot: [1, 1, 2], scale: 2 },
            ].map(settings => transforms.point(transforms.from(settings), [1, 1, 1])) };
        }
    }"#,
        )
        .await
        .unwrap();
    let config = json!({"position":[1,2,3],"rotation":[10,20,30],"scale":[2,3,4]});
    let g = graph(
        json!([{"id":"t","kind":"transform-3d","config":config},{"id":"m","kind":"matrices"}]),
        &[("t:transform", "m:t")],
    );
    let out = &engine.compile(&g).unwrap().run().unwrap()["m"];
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
    let g = graph(
        json!([{"id":"t","kind":"transform","config":{"position":[5,0]}},{"id":"o","kind":"outline"}]),
        &[("t:transform", "o:transform")],
    );
    let out = &engine.compile(&g).unwrap().run().unwrap()["o"]["path"];
    assert_eq!(*out, json!([[5, 0, 0], [6, 0, 0], [6, 1, 0]]));
}

struct Bench {
    live: LiveGraph,
    graph: Graph,
}
impl Bench {
    fn set(&mut self, node: &str, config: Value) {
        let node = self.graph.nodes.iter_mut().find(|n| n.id == node).unwrap();
        node.config.extend(config.as_object().unwrap().clone());
        self.live.update(&self.graph).unwrap();
    }
    fn drag(&mut self, node: &str, part: &str, by: (f64, f64), shift: bool) -> Value {
        let mut pull = |begin: bool, dx: f64, dy: f64| {
            let event = json!({"gesture":"drag","x":0.5,"y":0.5,"dx":dx,"dy":dy,"begin":begin,"shift":shift});
            json!(self.live.ui_action(node, part, &event).unwrap())
        };
        let config = json!(
            self.graph
                .nodes
                .iter()
                .find(|n| n.id == node)
                .unwrap()
                .config
        );
        for (key, value) in pull(true, 0., 0.).as_object().unwrap() {
            if let Some(before) = config.get(key) {
                assert_eq!(value, before, "{part} {key}");
            }
        }
        pull(false, by.0, by.1)
    }
}

async fn bench(nodes: Value, wires: &[(&str, &str)]) -> Bench {
    let graph = graph(nodes, wires);
    let live = library().await.live(&graph).unwrap();
    Bench { live, graph }
}

#[tokio::test]
async fn every_part_of_the_drafting_table_moves_its_own_setting() {
    let nodes = json!([
        {"id":"t","kind":"transform"},
        {"id":"xy","kind":"points"},
        {"id":"n","kind":"number","config":{"value":0}}
    ]);
    let mut b = bench(nodes, &[]).await;
    let paper = |x: f64, y: f64| (x * 24. / 270., y * 24. / 286.);
    let slid = b.drag("t", "slide 1", paper(1., -2.), false);
    assert_eq!(slid, json!({"position":[1,2],"square":1}));
    let slid = b.drag("t", "slide 1", paper(1.67, 0.4), false);
    assert_eq!(slid["position"], json!([1.65, -0.4]));
    let slid = b.drag("t", "slide 1", paper(1.67, 0.4), true);
    assert_eq!(slid["position"], json!([2, 0]));
    let slid = b.drag("t", "slide 2", paper(45., -45.), false);
    assert_eq!(slid, json!({"position":[8,7],"square":2}));
    b.set("t", json!({"position":[0.123,0.456]}));
    let slid = b.drag("t", "slide 1", paper(1., 0.), false);
    assert_eq!(slid["position"], json!([1.1, 0.456]));
    b.set("t", json!({"position":[0,0]}));
    assert_eq!(
        b.drag("t", "across 1", (48. / 22., 5.), false)["position"],
        json!([2, 0])
    );
    assert_eq!(
        b.drag("t", "up 1", (5., -24. / 22.), false)["position"],
        json!([0, 1])
    );

    let knob = |x: f64, y: f64| (x / 22., y / 22.);
    assert_eq!(
        b.drag("t", "turn", knob(-63., -63.), false),
        json!({"rotation":90})
    );
    assert_eq!(
        b.drag("t", "swing", knob(63., -63.), false),
        json!({"rotation":-90})
    );
    assert_eq!(
        b.drag("t", "turn", knob(-15., -45.), false),
        json!({"rotation":43})
    );
    assert_eq!(
        b.drag("t", "turn", knob(-15., -45.), true),
        json!({"rotation":45})
    );
    let mut turned = 0;
    b.drag("t", "turn", (0., 0.), false);
    for step in 1..=9 {
        let angle = f64::from(step * 80).to_radians();
        let to = knob(63. * angle.cos() - 63., -63. * angle.sin());
        let event = json!({"gesture":"drag","x":0.5,"y":0.5,"dx":to.0,"dy":to.1,"begin":false});
        let patch = json!(b.live.ui_action("t", "turn", &event).unwrap());
        turned = patch["rotation"].as_i64().unwrap();
        b.set("t", patch);
    }
    assert_eq!(turned, 720);

    b.set("t", json!({"rotation":0}));
    let tab = |x: f64, y: f64| (x / 16., y / 16.);
    assert_eq!(
        b.drag("t", "stretch", tab(12., -24.), false),
        json!({"scale":[1.5,2]})
    );
    assert_eq!(
        b.drag("t", "stretch", tab(-48., 0.), false),
        json!({"scale":[-1,1]})
    );
    b.set("t", json!({"scale":[2,1]}));
    assert_eq!(
        b.drag("t", "stretch", tab(24., 0.), true),
        json!({"scale":[3,1.5]})
    );
    b.set("t", json!({"scale":[1,1],"rotation":90}));
    assert_eq!(
        b.drag("t", "stretch", tab(0., -24.), false),
        json!({"scale":[2,1]})
    );

    b.set(
        "t",
        json!({"position":[1,1],"rotation":90,"scale":[2,1],"pivot":[0,0]}),
    );
    b.live.refresh(&["t".into()]).unwrap();
    let before = b.live.results()["t"].clone();
    let pin = b.drag("t", "pin 1", (1.2, -1.2), false);
    assert_eq!(pin["pivot"], json!([0.5, -1]));
    b.set("t", pin);
    b.live.refresh(&["t".into()]).unwrap();
    let after = b.live.results()["t"].clone();
    close(&after["transform"], before["transform"].clone());
    close(&after["position"], json!([2, 2]));

    b.graph.connections = graph(json!([]), &[("xy:value", "t:position")]).connections;
    b.live.update(&b.graph).unwrap();
    let slid = b.drag("t", "slide 1", paper(1., -1.), false);
    assert!(slid.get("position").is_none());
    b.graph.connections = graph(json!([]), &[("n:value", "t:rotation")]).connections;
    b.live.update(&b.graph).unwrap();
    assert_eq!(b.drag("t", "turn", knob(-63., -63.), false), json!({}));
}

#[tokio::test]
async fn every_ring_and_handle_of_the_stage_moves_its_own_setting() {
    let nodes = json!([
        {"id":"t","kind":"transform-3d","config":{"rotation":[20,30,40]}},
        {"id":"n","kind":"number","config":{"value":0}}
    ]);
    let mut b = bench(nodes, &[]).await;
    let ring_radius = 62.;
    let grid_step = 21.;
    let (yaw, pitch) = (30f64.to_radians(), 22f64.to_radians());
    let view = move |[x, y, z]: [f64; 3]| {
        (
            yaw.cos() * x - yaw.sin() * z,
            (yaw.sin() * x + yaw.cos() * z) * pitch.sin() - pitch.cos() * y,
        )
    };
    let pull =
        |from: (f64, f64), to: (f64, f64), k: f64| ((to.0 - from.0) * k, (to.1 - from.1) * k);
    let beads = |[x, y, z]: [f64; 3]| {
        [
            apply(euler([x, y, z]), [0., 1., 0.]),
            apply(euler([0., y, z]), [0., 0., 1.]),
            apply(euler([0., 0., z]), [1., 0., 0.]),
        ]
    };
    let start = [20., 30., 40.];
    for (i, part) in ["tilt", "swivel", "roll"].into_iter().enumerate() {
        for by in [-35., 12., 60.] {
            let mut turned = start;
            turned[i] += by;
            let (from, to) = (view(beads(start)[i]), view(beads(turned)[i]));
            let patch = b.drag("t", part, pull(from, to, ring_radius / 24.), false);
            close(&patch, json!({"rotation":turned}));
        }
    }
    let from = view([0., 0., 0.]);
    let up = pull(from, view([2., -1., 0.]), grid_step / 26.);
    assert_eq!(
        b.drag("t", "lift 1", up, false),
        json!({"position":[2,-1,0],"square":1})
    );
    let along = pull(from, view([-1.5, 0., 3.]), grid_step / 24.);
    assert_eq!(
        b.drag("t", "push 1", along, false),
        json!({"position":[-1.5,0,3],"square":1})
    );
    let far = pull(from, view([40., 0., 0.]), grid_step / 24.);
    assert_eq!(b.drag("t", "push 5", far, false)["position"][0], json!(20));
    b.graph.connections = graph(json!([]), &[("n:value", "t:rotation.x")]).connections;
    b.live.update(&b.graph).unwrap();
    let moved = b.drag("t", "tilt", (1., 1.), false);
    assert_eq!(moved["rotation"], json!([20, 30, 40]));
}

#[tokio::test]
async fn faces_show_the_result_and_only_offer_parts_that_can_move() {
    let nodes = json!([
        {"id":"p","kind":"transform","config":{"position":[3,1],"rotation":90}},
        {"id":"t","kind":"transform","config":{"position":[2,0]}},
        {"id":"solid","kind":"transform-3d"},
        {"id":"held","kind":"parent"},
        {"id":"a","kind":"apply-transform","config":{"points":[2,0,0]}},
        {"id":"back","kind":"apply-transform","config":{"to":"Local"}},
        {"id":"flat","kind":"transform","config":{"scale":[1,0]}},
        {"id":"n","kind":"number","config":{"value":30}}
    ]);
    let wires = [
        ("p:transform", "t:parent"),
        ("p:transform", "held:parent"),
        ("t:transform", "held:child"),
        ("t:transform", "a:transform"),
        ("flat:transform", "back:transform"),
    ];
    let mut b = bench(nodes, &wires).await;
    let ids: Vec<String> = b.graph.nodes.iter().map(|n| n.id.clone()).collect();
    fn face(b: &mut Bench, ids: &[String], node: &str) -> String {
        b.live.refresh(ids).unwrap();
        let frame = b.live.render(ids).unwrap();
        assert!(b.live.errors().is_empty(), "{:?}", b.live.errors());
        frame.displays[node].to_string()
    }
    let shown = face(&mut b, &ids, "t");
    for part in [
        "\"slide 1\"",
        "\"turn\"",
        "\"swing\"",
        "\"stretch\"",
        "\"pin 1\"",
    ] {
        assert!(shown.contains(part), "{part}");
    }
    assert!(shown.contains("Parent axes"));
    assert!(face(&mut b, &ids, "p").contains("World axes"));
    assert!(face(&mut b, &ids, "back").contains("A scale is 0"));
    assert_eq!(b.live.results()["a"]["value"], json!([3, 5]));

    let wires = graph(
        json!([]),
        &[
            ("n:value", "t:rotation"),
            ("n:value", "t:scale"),
            ("n:value", "solid:rotation.y"),
        ],
    );
    b.graph.connections.extend(wires.connections);
    b.live.update(&b.graph).unwrap();
    let shown = face(&mut b, &ids, "t");
    for part in ["\"turn\"", "\"swing\"", "\"stretch\""] {
        assert!(!shown.contains(part), "{part}");
    }
    assert_eq!(
        shown
            .matches(r#"{"type":"set","binding":"rotation""#)
            .count(),
        3
    );
    assert!(shown.contains("\"slide 1\"") && shown.contains("\"pin 1\""));
    let shown = face(&mut b, &ids, "solid");
    assert!(!shown.contains("\"tilt\"") && !shown.contains("\"swivel\""));
    assert!(shown.contains("\"roll\"") && shown.contains("\"lift 1\""));
}
