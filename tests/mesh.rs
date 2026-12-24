mod common;
use common::library_node;
use gemma::{Engine, Graph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::{collections::BTreeMap, time::Duration};

type Vec3 = [f64; 3];
type Bits = [u32; 3];

struct Vertex {
    position: [f32; 3],
    normal: Vec3,
    uv: [f64; 2],
    face: usize,
}

struct Surface {
    vertices: Vec<Vertex>,
    faces: Value,
}

fn minus(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn length(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}
fn close(a: Vec3, b: Vec3, tolerance: f64) -> bool {
    length(minus(a, b)) <= tolerance
}
fn vec3(value: &Value) -> Vec3 {
    [0, 1, 2].map(|k| value[k].as_f64().unwrap())
}

impl Vertex {
    fn at(&self) -> Vec3 {
        self.position.map(f64::from)
    }
    fn bits(&self) -> Bits {
        self.position.map(|n| (n + 0.0).to_bits())
    }
}

impl Surface {
    fn triangles(&self) -> impl Iterator<Item = &[Vertex]> {
        self.vertices.chunks(3)
    }

    fn ids(&self) -> Vec<usize> {
        let mut ids: Vec<_> = self.vertices.iter().map(|v| v.face).collect();
        ids.dedup();
        ids
    }

    fn edge(&self, face: usize, k: usize) -> Vec<Bits> {
        let mut points: Vec<_> = self
            .vertices
            .iter()
            .filter(|p| p.face == face)
            .filter_map(|p| {
                let [u, v] = p.uv;
                let (along, on) = match k {
                    0 => (u, v == 0.),
                    1 => (v, u == 1.),
                    2 => (1. - u, v == 1.),
                    _ => (1. - v, u == 0.),
                };
                on.then(|| ((along * 32.).round() as i64, p.bits()))
            })
            .collect();
        points.sort();
        points.dedup();
        points.into_iter().map(|(_, bits)| bits).collect()
    }
}

async fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    engine.register("mesh", library_node("mesh")).await.unwrap();
    engine
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let connections: Vec<_> = wires
        .iter()
        .map(|(a, out, b, input)| {
            json!({"from":{"node":a,"port":out}, "to":{"node":b,"port":input}})
        })
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":connections})).unwrap()
}

fn config(value: Value) -> Values {
    serde_json::from_value(value).unwrap()
}

fn surface(engine: &mut Engine, graph: &Graph, node: &str) -> Surface {
    let mut plan = engine.compile(graph).unwrap();
    let faces = plan.run().unwrap()[node]
        .get("faces")
        .cloned()
        .unwrap_or_default();
    let mut column = |key| match plan.read_buffer(node, "mesh", Some(key)).unwrap() {
        MediaBuffer::F32(data) => data,
        other => panic!("{other:?}"),
    };
    let (position, normal) = (column("position"), column("normal"));
    let (uv, face) = (column("uv"), column("face"));
    let vertices = (0..face.len())
        .map(|i| Vertex {
            position: [0, 1, 2].map(|k| position[3 * i + k]),
            normal: [0, 1, 2].map(|k| normal[3 * i + k].into()),
            uv: [0, 1].map(|k| uv[2 * i + k].into()),
            face: face[i] as usize,
        })
        .collect();
    Surface { vertices, faces }
}

fn made(engine: &mut Engine, config: Value) -> Surface {
    let graph = graph(json!([{"id":"m","kind":"mesh","config":config}]), &[]);
    surface(engine, &graph, "m")
}

#[tokio::test]
async fn a_cube_has_six_faces_that_read_like_the_documented_net() {
    let mut engine = engine().await;
    let cube = made(&mut engine, json!({"divisions": 1}));
    assert_eq!(cube.vertices.len(), 36);
    assert_eq!(cube.ids(), [0, 1, 2, 3, 4, 5]);
    let expected: [(&str, Vec3, Vec3, Vec3); 6] = [
        ("Front", [0., 0., 1.], [1., 0., 0.], [0., 1., 0.]),
        ("Right", [1., 0., 0.], [0., 0., -1.], [0., 1., 0.]),
        ("Back", [0., 0., -1.], [-1., 0., 0.], [0., 1., 0.]),
        ("Left", [-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
        ("Top", [0., 1., 0.], [1., 0., 0.], [0., 0., -1.]),
        ("Bottom", [0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
    ];
    for (id, (name, out, right, up)) in expected.into_iter().enumerate() {
        let face = &cube.faces[id];
        assert_eq!(face["id"], id);
        assert_eq!(face["name"], name);
        assert_eq!(face["size"], json!([1, 1]));
        assert_eq!(cross(right, up), out, "{name} is not right-handed");
        for v in cube.vertices.iter().filter(|v| v.face == id) {
            assert_eq!(v.normal, out, "{name}");
            let expected = [0, 1, 2].map(|k| {
                (out[k] + (2. * v.uv[0] - 1.) * right[k] + (2. * v.uv[1] - 1.) * up[k]) / 2.
            });
            assert_eq!(v.at(), expected, "{name} {:?}", v.uv);
        }
    }
    let hinge = |face, edge| json!({"face": face, "edge": edge});
    for (face, edge, neighbor) in [
        (0, 1, hinge(1, 3)),
        (1, 1, hinge(2, 3)),
        (2, 1, hinge(3, 3)),
        (3, 1, hinge(0, 3)),
        (0, 2, hinge(4, 0)),
        (0, 0, hinge(5, 2)),
    ] {
        assert_eq!(cube.faces[face]["neighbors"][edge], neighbor);
    }
}

#[tokio::test]
async fn every_solid_is_closed_and_wound_outward_with_exact_seams() {
    let mut engine = engine().await;
    for shape in ["Box", "Sphere"] {
        for divisions in [1, 2, 3, 7, 16, 32] {
            for size in [
                [1., 1., 1.],
                [3., 0.1, 0.7],
                [1e-6, 2e-6, 3e-6],
                [1234567.891, 0.3, 98765.4],
            ] {
                let name = format!("{shape} {divisions} {size:?}");
                let solid = made(
                    &mut engine,
                    json!({"shape": shape, "divisions": divisions,
                    "width": size[0], "height": size[1], "depth": size[2]}),
                );
                assert_eq!(solid.vertices.len(), 36 * divisions * divisions, "{name}");
                let largest = size.into_iter().fold(0., f64::max);

                let mut edges: BTreeMap<(Bits, Bits), i32> = BTreeMap::new();
                let mut volume = 0.;
                for t in solid.triangles() {
                    let [a, b, c] = [&t[0], &t[1], &t[2]];
                    for (from, to) in [(a, b), (b, c), (c, a)] {
                        *edges.entry((from.bits(), to.bits())).or_default() += 1;
                    }
                    volume += dot(a.at(), cross(b.at(), c.at())) / 6.;
                    assert!(t.iter().all(|v| v.face == a.face), "{name}");
                    let out = cross(minus(b.at(), a.at()), minus(c.at(), a.at()));
                    for v in t {
                        assert!((length(v.normal) - 1.).abs() < 1e-6, "{name}");
                        assert!(dot(out, v.normal) > 0., "{name}: a triangle faces inward");
                    }
                }
                for ((from, to), count) in &edges {
                    assert_eq!(*count, 1, "{name}: an edge is used twice");
                    assert_eq!(edges.get(&(*to, *from)), Some(&1), "{name}: a crack");
                }
                let full = size.iter().product::<f64>()
                    * if shape == "Box" {
                        1.
                    } else {
                        std::f64::consts::PI / 6.
                    };
                assert!(volume <= full * (1. + 1e-5), "{name}: {volume} > {full}");
                let least = match (shape, divisions) {
                    ("Box", _) => 1. - 1e-5,
                    (_, 16..) => 0.99,
                    _ => 0.3,
                };
                assert!(volume >= full * least, "{name}: {volume} < {full}");

                if shape == "Box" || divisions % 2 == 0 {
                    for (k, full) in size.into_iter().enumerate() {
                        let reach = solid.vertices.iter().map(|v| v.at()[k]).fold(0., f64::max);
                        assert_eq!(reach as f32, (full / 2.) as f32, "{name}");
                    }
                }

                for face in 0..6 {
                    for edge in 0..4 {
                        let next = &solid.faces[face]["neighbors"][edge];
                        let [other, back] =
                            ["face", "edge"].map(|key| next[key].as_u64().unwrap() as usize);
                        let mut line = solid.edge(other, back);
                        line.reverse();
                        assert_eq!(solid.edge(face, edge), line, "{name}: {face}/{edge}");
                        assert_eq!(line.len(), divisions + 1);
                        assert_eq!(
                            solid.faces[other]["neighbors"][back],
                            json!({"face": face, "edge": edge})
                        );
                        let [near, far] = [
                            &solid.faces[face]["corners"][edge]["position"],
                            &solid.faces[other]["corners"][(back + 1) % 4]["position"],
                        ]
                        .map(vec3);
                        assert!(close(near, far, 1e-12 * largest), "{name}");
                        let first = line[0].map(|n| f64::from(f32::from_bits(n)));
                        assert!(close(near, first, 1e-6 * largest), "{name}");
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn normals_and_lengths_match_the_true_ellipsoid() {
    let mut engine = engine().await;
    for size in [[1., 1., 1.], [3., 1., 0.6], [0.2, 5., 5.]] {
        let ball = made(
            &mut engine,
            json!({"shape": "Sphere", "divisions": 32,
            "width": size[0], "height": size[1], "depth": size[2]}),
        );
        let half = size.map(|n| n / 2.);
        for v in &ball.vertices {
            let p = v.at();
            let on: f64 = (0..3).map(|k| (p[k] / half[k]).powi(2)).sum();
            assert!((on - 1.).abs() < 1e-6);
            let slope = [0, 1, 2].map(|k| p[k] / half[k].powi(2));
            let expected = slope.map(|n| n / length(slope));
            assert!(
                close(v.normal, expected, 1e-5),
                "{:?} {expected:?}",
                v.normal
            );
        }
        for id in 0..6 {
            for axis in 0..2 {
                let mut line: Vec<_> = ball
                    .vertices
                    .iter()
                    .filter(|v| v.face == id && v.uv[1 - axis] == 0.5)
                    .map(|v| ((v.uv[axis] * 32.) as i64, v.at()))
                    .collect();
                line.sort_by_key(|(i, _)| *i);
                line.dedup_by_key(|(i, _)| *i);
                let long: f64 = line.windows(2).map(|w| length(minus(w[1].1, w[0].1))).sum();
                let told = ball.faces[id]["size"][axis].as_f64().unwrap();
                assert!(
                    (long / told - 1.).abs() < 1e-3,
                    "{id}/{axis}: {long} {told}"
                );
            }
        }
    }
}

#[tokio::test]
async fn faces_and_vertices_keep_their_identity() {
    let mut engine = engine().await;
    let cube = made(&mut engine, json!({"divisions": 5}));
    let names = |s: &Surface| -> Vec<_> {
        s.vertices
            .iter()
            .map(|v| (v.face, v.uv.map(f64::to_bits)))
            .collect()
    };
    for settings in [
        json!({"divisions": 5, "width": 4, "height": 0.01}),
        json!({"divisions": 5, "shape": "Sphere"}),
        json!({"divisions": 5, "shape": "Sphere", "depth": 9}),
        json!({"divisions": 5, "height": 0}),
    ] {
        let other = made(&mut engine, settings);
        assert_eq!(names(&cube), names(&other));
        for id in 0..6 {
            for key in ["id", "name", "neighbors"] {
                assert_eq!(cube.faces[id][key], other.faces[id][key]);
            }
        }
    }
    let ball = made(&mut engine, json!({"divisions": 5, "shape": "Sphere"}));
    for (a, b) in cube.vertices.iter().zip(&ball.vertices) {
        assert!((0..3).all(|k| a.position[k] * b.position[k] >= 0.));
    }
    let fine = made(&mut engine, json!({"divisions": 10, "shape": "Sphere"}));
    let known: BTreeMap<_, _> = fine
        .vertices
        .iter()
        .map(|v| ((v.face, v.uv.map(|n| (n * 10.).round() as i64)), v.at()))
        .collect();
    for v in &ball.vertices {
        let twin = known[&(v.face, v.uv.map(|n| (n * 10.).round() as i64))];
        assert!(close(v.at(), twin, 1e-7));
    }
    let sheet = made(
        &mut engine,
        json!({"divisions": 5, "shape": "Plane", "width": 2, "depth": 7}),
    );
    assert_eq!(sheet.vertices.len(), 6 * 25);
    assert_eq!(sheet.faces.as_array().unwrap().len(), 1);
    assert_eq!(sheet.faces[0]["neighbors"], json!([null, null, null, null]));
    assert_eq!(sheet.faces[0]["size"], json!([2, 1]));
    for (a, b) in cube.vertices.iter().zip(&sheet.vertices) {
        assert_eq!((a.face, a.uv, a.normal), (b.face, b.uv, b.normal));
        assert_eq!(b.position, [2. * a.position[0], a.position[1], 0.]);
    }
}

#[tokio::test]
async fn sizes_that_run_out_of_range_stay_usable() {
    let mut engine = engine().await;
    for shape in ["Box", "Sphere", "Plane"] {
        for size in [
            json!({"height": 0}),
            json!({"width": 0, "height": 0, "depth": 0}),
        ] {
            let mut settings = size.clone();
            settings["shape"] = json!(shape);
            settings["divisions"] = json!(4);
            for v in made(&mut engine, settings).vertices {
                assert!(v.position.iter().all(|n| n.is_finite()));
                assert!((length(v.normal) - 1.).abs() < 1e-6);
            }
        }
    }
    let empty = Values::new();
    for bad in [json!({"shape": "Cone"}), json!({"view": [0, 91]})] {
        assert!(
            engine
                .execute("mesh", &config(bad.clone()), &empty)
                .is_err(),
            "{bad}"
        );
    }
    let result = |engine: &mut Engine, settings: Value, inputs: Value| {
        engine.execute("mesh", &config(settings), &config(inputs))
    };
    assert_eq!(
        result(&mut engine, json!({}), json!({"width": -2})).unwrap()["faces"],
        result(&mut engine, json!({}), json!({"width": 0})).unwrap()["faces"]
    );
    for (given, used) in [(0., 1.), (33., 32.), (2.6, 3.)] {
        let mut made = |n: f64| made(&mut engine, json!({ "divisions": n })).vertices.len();
        assert_eq!(made(given), made(used), "{given}");
    }
    assert!(result(&mut engine, json!({}), json!({"width": 1e31})).is_err());
    for missing in ["width", "height", "depth", "divisions"] {
        let result = result(&mut engine, json!({}), json!({missing: null})).unwrap();
        assert!(
            result["mesh"].is_null() && result["faces"].is_null(),
            "{missing}"
        );
    }
    let plane = result(
        &mut engine,
        json!({"shape": "Plane"}),
        json!({"depth": null}),
    );
    assert!(!plane.unwrap()["mesh"].is_null());
}

#[tokio::test]
async fn an_animated_size_keeps_the_topology_and_turning_the_view_keeps_the_mesh() {
    let mut engine = engine().await;
    for kind in ["pulse", "relay"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let mut g = graph(
        json!([{"id":"p","kind":"pulse"}, {"id":"m","kind":"mesh","config":{"shape":"Sphere"}}]),
        &[("p", "value", "m", "height")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["m".to_string(), "p".to_string()];
    let read = |live: &mut gemma::LiveGraph, key| match live.read_buffer("m", "mesh", Some(key)) {
        Ok(MediaBuffer::F32(data)) => data,
        other => panic!("{other:?}"),
    };
    let mut seen = Vec::new();
    for step in 1..=5 {
        let now = Duration::from_millis(170 * step);
        assert!(live.advance_to(now, 200).unwrap().reached);
        live.refresh(&ids).unwrap();
        let height = live.results()["p"]["value"].as_f64().unwrap();
        let position = read(&mut live, "position");
        let top = position
            .iter()
            .skip(1)
            .step_by(3)
            .copied()
            .fold(0., f32::max);
        assert!(
            (f64::from(top) - height / 2.).abs() < 1e-6,
            "{top} {height}"
        );
        seen.push((read(&mut live, "face"), read(&mut live, "uv"), height));
    }
    assert!(
        seen.windows(2)
            .all(|w| w[0].0 == w[1].0 && w[0].1 == w[1].1)
    );
    assert!(seen.windows(2).any(|w| w[0].2 != w[1].2));

    g.connections.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    let before = live.results()["m"]["mesh"].clone();
    g.nodes[1].config.insert("view".into(), json!([10, 20]));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["m"]["mesh"], before);
}

#[tokio::test]
async fn a_point_is_found_again_by_its_face_and_coordinates() {
    let mut engine = engine().await;
    let source = format!(
        r#"
        import {{ array, input, number, vector }} from "@gemma/core";
        import {{ Surface, surfacePoints }} from {:?};
        export default {{
            inputs: {{ mesh: Surface, spots: input(array(vector(3)), []) }},
            outputs: {{ points: array(array(array(number()))) }},
            execute({{ inputs }}) {{
                const find = surfacePoints(inputs.mesh);
                return {{ points: inputs.spots.map(spot => {{
                    const p = find(...spot);
                    return p ? [p.position, p.normal, p.tangent, p.bitangent].map(v => [...v]) : [];
                }}) }};
            }},
        }};"#,
        concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/scene/surface.js")
    );
    engine.register("probe", source).await.unwrap();
    let mut probe = |settings: Value, spots: Vec<[f64; 3]>| -> Vec<Vec<Vec3>> {
        let g = graph(
            json!([{"id":"m","kind":"mesh","config":settings},
                {"id":"p","kind":"probe","config":{"spots":spots}}]),
            &[("m", "mesh", "p", "mesh")],
        );
        let result = engine.compile(&g).unwrap().run().unwrap()["p"]["points"].clone();
        let points = result.as_array().unwrap().iter();
        points
            .map(|p| p.as_array().unwrap().iter().map(vec3).collect())
            .collect()
    };

    let found = probe(
        json!({"width": 2, "height": 3, "depth": 4, "divisions": 5}),
        vec![
            [1., 0.25, 0.5],
            [4., 1., 1.],
            [0., 1.5, 0.5],
            [6., 0.5, 0.5],
        ],
    );
    let expected = [
        [[1., 0., 1.], [1., 0., 0.], [0., 0., -1.], [0., 1., 0.]],
        [[1., 1.5, -2.], [0., 1., 0.], [1., 0., 0.], [0., 0., -1.]],
    ];
    for (found, expected) in found.iter().zip(expected) {
        for (a, b) in found.iter().zip(expected) {
            assert!(close(*a, b, 1e-6), "{a:?} {b:?}");
        }
    }
    assert!(found[2].is_empty() && found[3].is_empty());

    for shape in ["Box", "Sphere"] {
        let settings = json!({"shape": shape, "width": 2, "height": 0.7, "divisions": 6});
        let on = |edge: usize, t: f64| match edge {
            0 => [t, 0.],
            1 => [1., t],
            2 => [1. - t, 1.],
            _ => [0., 1. - t],
        };
        let hinges = [
            (0, 1, 1, 3),
            (1, 1, 2, 3),
            (2, 1, 3, 3),
            (3, 1, 0, 3),
            (0, 2, 4, 0),
            (1, 2, 4, 1),
            (2, 2, 4, 2),
            (3, 2, 4, 3),
            (0, 0, 5, 2),
            (1, 0, 5, 1),
            (2, 0, 5, 0),
            (3, 0, 5, 3),
        ];
        let mut spots = Vec::new();
        for (a, i, b, k) in hinges {
            for t in [0., 0.13, 0.5, 0.77, 1.] {
                let ([u, v], [s, t]) = (on(i, t), on(k, 1. - t));
                spots.extend([[a as f64, u, v], [b as f64, s, t]]);
            }
        }
        for pair in probe(settings, spots).chunks(2) {
            assert!(close(pair[0][0], pair[1][0], 1e-6), "{shape} {pair:?}");
            if shape == "Sphere" {
                assert!(close(pair[0][1], pair[1][1], 1e-5), "{shape} {pair:?}");
            }
            for [_, normal, tangent, bitangent] in pair.iter().map(|p| [p[0], p[1], p[2], p[3]]) {
                assert!(close(cross(tangent, bitangent), normal, 1e-6), "{shape}");
                assert!((length(tangent) - 1.).abs() < 1e-6 && dot(tangent, normal).abs() < 1e-6);
            }
        }
    }
}
