use crate::common::{graphics, library_node};
use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Values};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    f64::consts::PI,
    time::Duration,
};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

type Vec3 = [f64; 3];
type Bits = [u32; 3];

struct Vertex {
    position: [f32; 3],
    normal: Vec3,
    uv: [f32; 2],
    face: i64,
}

#[derive(Deserialize)]
struct Face {
    id: i64,
    name: String,
    size: [f64; 2],
    corners: Vec<[f64; 2]>,
    neighbors: Vec<Option<Edge>>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
struct Edge {
    face: i64,
    edge: usize,
}

struct Solid {
    vertices: Vec<Vertex>,
    faces: Vec<Face>,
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
fn bits<const N: usize>(numbers: [f32; N]) -> [u32; N] {
    numbers.map(|n| (n + 0.).to_bits())
}

impl Vertex {
    fn at(&self) -> Vec3 {
        let [x, y, z] = self.position;
        [x.into(), y.into(), z.into()]
    }
}

#[derive(Default)]
struct Places(HashMap<(i64, [u32; 2]), Vec<Vec3>>);

impl Places {
    fn corner(&self, face: &Face, k: usize) -> &[Vec3] {
        let uv = bits(face.corners[k % face.corners.len()].map(|n| n as f32));
        self.0.get(&(face.id, uv)).map_or(&[], Vec::as_slice)
    }
}

impl Solid {
    fn triangles(&self) -> impl Iterator<Item = &[Vertex]> {
        self.vertices.chunks(3)
    }

    fn ids(&self) -> Vec<i64> {
        self.faces.iter().map(|face| face.id).collect()
    }

    fn face(&self, id: i64) -> &Face {
        self.faces.iter().find(|face| face.id == id).unwrap()
    }

    fn places(&self) -> Places {
        let mut places = Places::default();
        for v in &self.vertices {
            places
                .0
                .entry((v.face, bits(v.uv)))
                .or_default()
                .push(v.at());
        }
        places
    }

    fn volume(&self) -> f64 {
        self.triangles()
            .map(|t| dot(t[0].at(), cross(t[1].at(), t[2].at())) / 6.)
            .sum()
    }

    fn reach(&self) -> f64 {
        let numbers = self.vertices.iter().flat_map(|v| v.at());
        numbers.fold(0., |most, n| n.abs().max(most))
    }

    #[track_caller]
    fn check(&self, name: &str, closed: bool, folded: bool) {
        let size = self.reach();
        let mut points: HashMap<Bits, u32> = HashMap::new();
        let mut point = |place| {
            let next = points.len() as u32;
            *points.entry(place).or_insert(next)
        };
        let mut edges = Vec::new();
        let mut sides = Vec::new();
        let places = self.places();
        for t in self.triangles() {
            let [a, b, c] = [&t[0], &t[1], &t[2]];
            assert!(t.iter().all(|v| v.face == a.face), "{name}: two faces");
            let [i, j, k] = [a, b, c].map(|v| point(bits(v.position)));
            for side in [(i, j), (j, k), (k, i)] {
                edges.push(side);
                sides.push((a.face, side));
            }
            let out = cross(minus(b.at(), a.at()), minus(c.at(), a.at()));
            let area = length(out);
            for v in t {
                assert!((length(v.normal) - 1.).abs() < 1e-5, "{name}: {}", v.face);
                let flat = area < 1e-5 * size * size;
                let leans = dot(out, v.normal) < 0.9 * area;
                assert!(
                    folded || flat || !leans,
                    "{name}: a normal of {} leans",
                    v.face
                );
            }
            let [p, q, r] = [a, b, c].map(|v| v.uv.map(f64::from));
            let turn = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            assert!(turn > -1e-7, "{name}: {} is mirrored", a.face);
        }
        let mut backs: Vec<_> = edges.iter().map(|(from, to)| (*to, *from)).collect();
        edges.sort_unstable();
        backs.sort_unstable();
        sides.sort_unstable();
        assert_eq!(edges == backs, closed, "{name}");

        let own: BTreeSet<_> = self.vertices.iter().map(|v| v.face).collect();
        let ids: BTreeSet<_> = self.ids().into_iter().collect();
        let names: BTreeSet<_> = self.faces.iter().map(|face| &face.name).collect();
        assert_eq!(own, ids, "{name}");
        let count = self.faces.len();
        assert_eq!([ids.len(), names.len()], [count, count], "{name}");

        let at = |places: &[Vec3]| points[&bits(places[0].map(|n| n as f32))];
        let near = |a: &[Vec3], b: &[Vec3]| {
            (a.iter()).any(|a| b.iter().any(|b| length(minus(*a, *b)) <= 1e-6 * size))
        };
        for face in &self.faces {
            let Face { id, neighbors, .. } = face;
            assert_eq!(face.corners.len(), neighbors.len(), "{name}: {id}");
            for (k, next) in neighbors.iter().enumerate() {
                let start = places.corner(face, k);
                assert!(!start.is_empty(), "{name}: corner {k} of {id} is no vertex");
                let Some(next) = next else {
                    assert!(!closed, "{name}: {id} ends at edge {k}");
                    continue;
                };
                let other = self.face(next.face);
                let back = Edge { face: *id, edge: k };
                assert_eq!(other.neighbors[next.edge], Some(back), "{name}: {id}/{k}");
                let end = places.corner(face, k + 1);
                let [to, from] = [next.edge, next.edge + 1].map(|k| places.corner(other, k));
                assert!(
                    near(start, from) && near(end, to),
                    "{name}: {id}/{k} and {next:?} have other ends"
                );
                assert!(
                    *id >= 0 && next.face >= 0
                        || sides.binary_search(&(*id, (at(start), at(end)))).is_ok(),
                    "{name}: {id}/{k} is not one straight edge"
                );
            }
        }
    }
}

fn graph(kind: &str, inputs: &Value, config: Value) -> Graph {
    let mut nodes = vec![json!({"id":"n","kind":kind,"config":config})];
    let mut wires = Vec::new();
    for (port, value) in inputs.as_object().unwrap() {
        let source = if value.is_object() { "path" } else { "fixed" };
        nodes.push(json!({"id":port,"kind":source,"config":{"value":value}}));
        wires.push(json!({"from":{"node":port,"port":"value"},"to":{"node":"n","port":port}}));
    }
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
}

async fn prepare(mut engine: Engine) -> Engine {
    for kind in ["extrude", "sweep", "fixed"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let source = format!(
        r#"import {{ path }} from "{ROOT}/libraries/graphics/index.js";
        export default {{
            config: {{ value: null }}, validate: {{ value: () => true }}, outputs: {{ value: path() }},
            execute: ({{ config: {{ value }} }}) => ({{ value }}),
        }};"#
    );
    engine.register("path", source).await.unwrap();
    engine
}

async fn editor() -> Engine {
    let prelude = include_str!("../src/prelude.js");
    prepare(Engine::for_editor(prelude, Duration::from_secs(5)).unwrap()).await
}

struct Bench(Engine);

impl Bench {
    async fn new() -> Self {
        Self(prepare(Engine::new().unwrap()).await)
    }

    fn make(&mut self, kind: &str, inputs: Value, config: Value) -> Solid {
        let mut plan = self.0.compile(&graph(kind, &inputs, config)).unwrap();
        let faces = plan.run().unwrap()["n"]["mesh"]["faces"].clone();
        let mut column = |key| match plan.read_buffer("n", "mesh", Some(key)).unwrap() {
            MediaBuffer::F32(data) => data,
            other => panic!("{other:?}"),
        };
        let (position, normal) = (column("position"), column("normal"));
        let (uv, face) = (column("uv"), column("face"));
        let vertices = (0..face.len()).map(|i| Vertex {
            position: [0, 1, 2].map(|k| position[3 * i + k]),
            normal: [0, 1, 2].map(|k| normal[3 * i + k].into()),
            uv: [0, 1].map(|k| uv[2 * i + k]),
            face: face[i] as i64,
        });
        Solid {
            vertices: vertices.collect(),
            faces: serde_json::from_value(faces).unwrap(),
        }
    }

    fn result(&mut self, kind: &str, inputs: Value, config: Value) -> Result<Values, String> {
        let [inputs, config] = [inputs, config].map(|v| serde_json::from_value(v).unwrap());
        let result = self.0.execute(kind, &config, &inputs);
        result
            .map(|values| values.into_iter().collect())
            .map_err(|error| error.to_string())
    }
}

fn corners(points: &[[f64; 2]], closed: bool) -> Value {
    let knots: Vec<_> = (points.iter().map(|[x, y]| [*x, *y, 0., 0., 0., 0.])).collect();
    json!({"closed": closed, "knots": knots})
}
fn path(contours: &[Value]) -> Value {
    json!({ "contours": contours })
}

async fn library(code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"
        import * as d from "{ROOT}/libraries/graphics/index.js";
        import {{ surfacePoints }} from "{ROOT}/libraries/scene/surface.js";
        import {{ region }} from "{ROOT}/libraries/scene/region.js";
        import extrude from "{ROOT}/libraries/scene/extrude.js";
        import sweep from "{ROOT}/libraries/scene/sweep.js";
        const {{ abs, hypot, max, min, PI }} = Math;
        const path = (...contours) => ({{ contours }}), hole = contour => d.reverse(path(contour)).contours[0];
        const box = (width, height, more) => d.rectangle({{ width, height, ...more }});
        const disk = (width, more) => d.ellipse({{ width, height: width, ...more }});
        const outlines = {{
          square: path(box(300, 200)), clockwise: path(hole(box(300, 200))), disk: path(disk(300)),
          soft: path(box(300, 200, {{ cornerRadius: 40 }})), hexagon: path(d.polygon({{ width: 300, height: 200, sides: 6 }})),
          drop: path({{ closed: true, knots: [d.knot([0, -120], [180, 200], [-180, 200])] }}),
          ring: path(disk(300), hole(disk(180))), island: path(box(300, 200), hole(box(200, 120)), disk(60)),
          target: path(disk(300), hole(disk(220)), disk(140), hole(disk(60))),
          plate: path(box(300, 200), ...[-100, 0, 100].map(x => hole(disk(70, {{ position: [x, 20] }})))),
          slit: path(box(400, 300), hole(box(20, 20, {{ position: [0, -20] }})), hole(box(360, 10, {{ position: [0, -55] }}))),
          fence: path(box(400, 300), hole(box(20, 20, {{ position: [50, 0] }})), hole(box(10, 290, {{ position: [-100, 0] }}))),
          kite: path(d.polyline([[-150, 0], [0, -200], [150, 0], [0, 200]], true), ...[[-106, -41], [-104, 49]].map(position => hole(box(8, 8, {{ position }})))),
          cross: path(box(300, 80), box(80, 300)), twice: path(box(200, 200), box(200, 200)),
          bite: path(box(300, 200), hole(disk(160, {{ position: [110, 60] }}))),
          apart: path(box(100, 100, {{ position: [-100, 0] }}), box(100, 60, {{ position: [100, 0] }})),
          corner: path(box(100, 100, {{ position: [-50, -50] }}), box(100, 100, {{ position: [50, 50] }})),
          wall: path(box(100, 100, {{ position: [-50, 0] }}), box(100, 160, {{ position: [50, 0] }})),
          eight: path(d.polyline([[-150, -80], [150, 80], [150, -80], [-150, 80]], true)),
          star: path(d.polyline([0, 1, 2, 3, 4].map(i => [150 * Math.sin(i * 0.8 * PI), 150 * Math.cos(i * 0.8 * PI)]), true)),
          curl: path(d.through([[-150, -60], [120, 90], [0, 140], [-80, -120], [150, -40]], true)),
          tooth: path(d.polyline([[-100, -100], [100, -100], [100, 100], [100, 40], [-100, 40]], true)),
        }};
        const ways = {{
          straight: path(d.polyline([[-300, 0], [300, 0]])), wave: path(d.through([[-300, -100], [-100, 100], [100, -100], [300, 100]])),
          circle: path(disk(400)), spiral: path(d.through(Array.from({{ length: 40 }}, (_, i) => [(90 + 6 * i) * Math.cos(i / 4), (90 + 6 * i) * Math.sin(i / 4)]))),
          bend: path(d.polyline([[-200, -100], [100, -100], [100, 200]])), frame: path(box(400, 300)),
          zigzag: path(d.polyline([[-300, -60], [-100, 100], [80, -110], [300, 80]])), pair: path(box(400, 300), d.polyline([[-50, 0], [50, 0]])),
        }};
        const uturn = (r, far, k = 0.5522847498 * r) => path({{ closed: false, knots: [d.knot([-far, r]), d.knot([0, r], [0, 0], [k, 0]), d.knot([r, 0], [0, k], [0, -k]), d.knot([0, -r], [k, 0]), d.knot([-far, -r])] }});
        const tight = {{
          uturn: uturn(10, 200), short: uturn(10, 12), dot: path(disk(20)), oval: path(d.ellipse({{ width: 300, height: 30 }})),
          soft: path(box(400, 300, {{ cornerRadius: 10 }})), bow: path(d.polyline([[-200, 0], [0, 0], [1, 0.1]])),
          cramped: path(d.polyline([[0, 0], [8, 0], [8, 8], [16, 8], [16, 0], [200, 0]])), needle: path(d.polyline([[-200, 0], [0, 0], [-200, 1]])),
          back: path(d.polyline([[-200, 0], [0, 0], [-100, 0]])), slit: path(box(200, 10)), triangle: path(d.polyline([[0, 0], [20, 0], [10, 15]], true)),
          cusp: path({{ closed: false, knots: [d.knot([-100, 0], [0, 0], [300, 160]), d.knot([100, 0], [-300, 160])] }}),
          scribble: path(d.polyline(Array.from({{ length: 60 }}, (_, i) => [90 * Math.sin(i * i), 90 * Math.cos(3 * i * i)]))),
          waves: path(d.through(Array.from({{ length: 30 }}, (_, i) => [12 * i - 180, i % 2 ? 40 : -40]))),
        }};
        const profiles = {{
          round: path(disk(60)), bar: path(box(60, 40)), soft: path(box(60, 40, {{ cornerRadius: 10 }})),
          pipe: path(disk(60), hole(disk(40))), twin: path(disk(24, {{ position: [-18, 0] }}), disk(24, {{ position: [18, 0] }})),
          beside: path(disk(30, {{ position: [40, 10] }})), ribbon: path(d.line({{ width: 60, height: 0 }})),
        }};
        const run = (node, inputs, config) => node.execute({{
          inputs: {{ depth: 100, rotation: 0, start: 0, end: 1, curveSteps: node.inputs.curveSteps.value, ...inputs }}, config: {{ ...node.config, ...config }},
        }});
        const vector = (data, i) => [data[3 * i], data[3 * i + 1], data[3 * i + 2]];
        function columns({{ mesh }}) {{
          const [position, normal, uv, face] = ["position", "normal", "uv", "face"].map(key => readBuffer(mesh, key));
          return Array.from(face, (id, i) => ({{ position: vector(position, i), normal: vector(normal, i), u: uv[2 * i], v: uv[2 * i + 1], id }}));
        }}
        function facing(solid) {{
          const v = columns(solid);
          let sum = 0;
          for (let i = 0; i < v.length; i += 3) if (v[i].normal[2] > 0.999) {{
            const [[ax, ay], [bx, by], [cx, cy]] = [v[i], v[i + 1], v[i + 2]].map(({{ position }}) => position);
            sum += ((bx - ax) * (cy - ay) - (by - ay) * (cx - ax)) / 2;
          }}
          return sum;
        }}
        const covered = layer => {{
          const pixels = d.pixels([{{ layers: [layer] }}], {{ width: 420, height: 420 }});
          let sum = 0;
          for (let i = 3; i < pixels.length; i += 4) sum += pixels[i];
          return sum / 255;
        }};
        export default {{
            outputs: {{ result: any() }},
            execute: () => ({{ result: (() => {{ {code} }})() }}),
        }};"#
    );
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

#[tokio::test]
async fn a_plate_with_a_hole_takes_its_faces_from_the_knots() {
    let mut bench = Bench::new().await;
    let plate = path(&[
        corners(&[[0., 0.], [40., 0.], [40., 30.], [0., 30.]], true),
        corners(&[[10., 20.], [30., 20.], [30., 10.], [10., 10.]], true),
    ]);
    let solid = bench.make("extrude", json!({"path":plate}), json!({"depth":8}));
    solid.check("plate", true, false);
    type Wall = (i64, [f64; 2], [f64; 2], [f64; 2], f64);
    let walls: [Wall; 8] = [
        (0, [0., 0.], [1., 0.], [0., -1.], 40.),
        (1, [40., 0.], [0., 1.], [1., 0.], 30.),
        (2, [40., 30.], [-1., 0.], [0., 1.], 40.),
        (3, [0., 30.], [0., -1.], [-1., 0.], 30.),
        (1000, [10., 20.], [1., 0.], [0., -1.], 20.),
        (1001, [30., 20.], [0., -1.], [-1., 0.], 10.),
        (1002, [30., 10.], [-1., 0.], [0., 1.], 20.),
        (1003, [10., 10.], [0., 1.], [1., 0.], 10.),
    ];
    assert_eq!(solid.ids()[..2], [-1, -2]);
    assert_eq!(solid.ids()[2..], walls.map(|wall| wall.0));
    for v in &solid.vertices {
        let ([u, t], [x, y, z]) = (v.uv.map(f64::from), v.at());
        if v.face < 0 {
            let front = v.face == -1;
            let side = if front { 1. } else { -1. };
            let across = if front { x / 40. } else { 1. - x / 40. };
            assert_eq!((v.normal, z), ([0., 0., side], 4. * side));
            assert!((u - across).abs() < 1e-6 && (t - y / 30.).abs() < 1e-6);
            continue;
        }
        let (_, from, way, out, long) = walls.into_iter().find(|w| w.0 == v.face).unwrap();
        assert_eq!(v.normal, [out[0], out[1], 0.], "{}", v.face);
        let place = [0, 1].map(|k| from[k] + u * long * way[k]);
        assert_eq!([x, y, z], [place[0], place[1], 8. * t - 4.], "{}", v.face);
    }
    for (id, name, size) in [
        (-1, "Front", [40., 30.]),
        (-2, "Back", [40., 30.]),
        (0, "Side 0", [40., 8.]),
        (1002, "Side 1002", [20., 8.]),
    ] {
        let face = solid.face(id);
        assert_eq!((face.name.as_str(), face.size), (name, size));
    }
    for (wall, before, after) in [(0, 3, 1), (3, 2, 0), (1000, 1003, 1001), (1003, 1002, 1000)] {
        let face = solid.face(wall);
        let next = |k: usize| face.neighbors[k].unwrap();
        assert_eq!([next(0).face, next(2).face], [-2, -1]);
        let beside = [(after, 3), (before, 1)].map(|(face, edge)| Edge { face, edge });
        assert_eq!([next(1), next(3)], beside);
    }
    let places = solid.places();
    for id in [-1, -2] {
        let face = solid.face(id);
        assert_eq!(face.corners.len(), 10);
        let own: Vec<_> = (0..10)
            .filter(|k| face.neighbors[*k].unwrap().face == id)
            .collect();
        assert_eq!(own.len(), 2, "{id}");
        assert_eq!(face.neighbors[own[0]].unwrap().edge, own[1]);
        let cut: BTreeSet<_> = [own[0], (own[0] + 1) % 10]
            .map(|k| places.corner(face, k)[0])
            .map(|[x, y, _]| [x as i64, y as i64])
            .into();
        assert_eq!(cut, [[0, 0], [10, 10]].into(), "{id}");
    }
    let front = solid.face(-1).neighbors[0].unwrap();
    let back = solid.face(-2).neighbors[9].unwrap();
    assert_eq!([front, back], [2, 0].map(|edge| Edge { face: 0, edge }));
}

#[tokio::test]
async fn every_solid_is_closed_and_its_faces_know_each_other() {
    let shapes = library("return { outlines, ways, profiles };").await;
    let mut bench = Bench::new().await;
    for (name, outline) in shapes["outlines"].as_object().unwrap() {
        for config in [
            json!({"depth":80,"curveSteps":4}),
            json!({"depth":0.01,"curveSteps":1}),
            json!({"depth":0,"curveSteps":4}),
        ] {
            let what = format!("{name} {config}");
            let solid = bench.make("extrude", json!({"path":outline}), config.clone());
            assert!(solid.vertices.len() >= 24, "{what}");
            solid.check(&what, true, config["curveSteps"] == 1);
        }
    }
    let mut turn = 0;
    for (way, line) in shapes["ways"].as_object().unwrap() {
        let mut volumes = BTreeMap::new();
        for (name, profile) in shapes["profiles"].as_object().unwrap() {
            for config in [json!({}), json!({"start":0.13,"end":0.71,"rotation":30})] {
                let whole = name == "bar" && config["end"].is_null();
                turn += 1;
                let joins = ["Cut", "Round", "Sharp"].into_iter().enumerate();
                for (_, join) in joins.filter(|(i, _)| whole || turn % 3 == *i) {
                    let mut config = config.clone();
                    config["join"] = json!(join);
                    let what = format!("{name} on {way} {config}");
                    let inputs = json!({"path":line,"profile":profile});
                    let solid = bench.make("sweep", inputs, config.clone());
                    solid.check(&what, name != "ribbon", false);
                    if whole {
                        volumes.insert(join, solid.volume());
                    }
                }
            }
        }
        let [cut, round, sharp] = ["Cut", "Round", "Sharp"].map(|join| volumes[join]);
        if ["bend", "zigzag", "frame", "pair"].contains(&way.as_str()) {
            assert!(cut < round && round < sharp, "{way}: {volumes:?}");
        } else {
            assert_eq!([cut, round], [sharp, sharp], "{way}");
        }
        let long = match way.as_str() {
            "straight" => 600.,
            "circle" => 400. * 16. * (PI / 16.).sin(),
            "bend" => 600.,
            "frame" => 1400.,
            "pair" => 1500.,
            _ => continue,
        };
        let ratio = sharp / (60. * 40. * long);
        assert!((ratio - 1.).abs() < 2e-3, "{way}: {ratio}");
    }
}

#[tokio::test]
async fn the_solids_cover_what_paint_covers() {
    let result = library(
        r#"
        const black = [0, 0, 0, 1], stroke = { paint: black, width: 40, cap: "Flat", dash: [], offset: 0 };
        const lines = {
          bend: ways.bend, zigzag: path(d.polyline([[-190, -60], [-60, 90], [50, -90], [190, 60]])), frame: path(box(300, 200)),
          spike: path(d.polyline([[-150, -60], [120, -60], [-100, 125]])),
          leaf: path({ closed: true, knots: [d.knot([-150, 0], [110, 45], [110, -45]), d.knot([150, 0], [-110, -45], [-110, 45])] }),
          needle: path(d.polyline([[-150, -30], [150, -30], [-145.4, 22]])), wave: path(d.through([[-180, -60], [-60, 60], [60, -60], [180, 60]])),
        };
        const filled = Object.entries(outlines).map(([name, path]) => [name, facing(run(extrude, { path, curveSteps: 32 })), covered({ path, fill: black })]);
        const profile = path(d.line({ width: 40, height: 0 }));
        const stroked = Object.entries(lines).flatMap(([name, path]) => Object.keys({ Sharp: 0, Round: 0, Cut: 0 }).map(join =>
          [name + " " + join, facing(run(sweep, { path: d.transform(path, [0.9, 0, 0, 0.9, 0, 0]), profile, curveSteps: 32 }, { join })),
            covered({ path: d.transform(path, [0.9, 0, 0, 0.9, 0, 0]), stroke: { ...stroke, join } })]));
        return { filled, stroked };"#,
    )
    .await;
    for kind in ["filled", "stroked"] {
        let rows = result[kind].as_array().unwrap();
        assert!(rows.len() >= 15);
        for row in rows {
            let [own, paint] = [1, 2].map(|i| row[i].as_f64().unwrap());
            assert!((own - paint).abs() < 2. + 1e-3 * paint, "{row}");
        }
    }
    let area = |name: &str| {
        let rows = result["stroked"].as_array().unwrap();
        rows.iter().find(|row| row[0] == name).unwrap()[1]
            .as_f64()
            .unwrap()
    };
    let [sharp, round, cut] = ["Sharp", "Round", "Cut"].map(|join| area(&format!("bend {join}")));
    assert!((sharp - cut - 200.).abs() < 0.1, "{sharp} {cut}");
    assert!((sharp - round - 400. * (1. - PI / 4.)).abs() < 0.3);
    assert_eq!(area("needle Sharp"), area("needle Cut"));
}

#[tokio::test]
async fn every_point_of_a_tube_lies_where_measure_puts_it() {
    let result = library(
        r#"
        function sides({ contours: [contour] }) {
          const { knots } = contour, whole = d.segments(contour).every(d.straight);
          return whole ? knots.map((knot, i) => d.measure({ closed: false, knots: [knot, knots[(i + 1) % knots.length]] })) : [d.measure(contour)];
        }
        const found = [];
        for (const name of ["straight", "wave", "circle", "spiral"]) for (const kind of ["round", "bar"]) for (const roll of [0, 90, 37, -400]) {
          const [start, end] = found.length % 5 % 2 ? [0, 1] : [0.21, 0.64];
          const way = d.measure(ways[name].contours[0]), parts = sides(profiles[kind]), angle = roll * PI / 180;
          const turn = ([x, y]) => [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];
          let off = 0, lean = 0, low = 1, high = 0;
          for (const { position, normal, u, v, id } of columns(run(sweep, { path: ways[name], profile: profiles[kind], rotation: roll, start, end }))) {
            if (id < 0) continue;
            const { position: [x, y], tangent: [tx, ty] } = way.at(v * way.length), part = parts[id], at = part.at(u * part.length);
            const place = ([side, up]) => [-ty * side, tx * side, up], [side, up] = turn(at.position), out = place(turn([at.tangent[1], -at.tangent[0]]));
            const expected = place([side, up]);
            off = max(off, hypot(position[0] - x - expected[0], position[1] - y - expected[1], position[2] - expected[2]));
            lean = max(lean, hypot(...normal.map((n, i) => n - out[i])));
            low = min(low, v), high = max(high, v);
          }
          found.push([[name, kind, roll, start, end], off, lean, low, high]);
        }
        return found;"#,
    )
    .await;
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 32);
    for row in rows {
        let [off, lean, low, high] = [1, 2, 3, 4].map(|i| row[i].as_f64().unwrap());
        assert!(off < 1e-3 && lean < 1e-3, "{row}");
        let ends = [3, 4].map(|i| row[0][i].as_f64().unwrap());
        assert!((low - ends[0]).abs() < 1e-6 && (high - ends[1]).abs() < 1e-6);
    }
}

#[tokio::test]
async fn a_growing_tube_ends_at_its_tip_and_leaves_the_rest_alone() {
    let result = library(
        r#"
        const smooth = { straight: 0, wave: 0, circle: 0, spiral: 0, pair: 0 };
        const found = [], line = ({ id, u }) => id + " " + u, numbers = ({ position, normal, v }) => [...position, ...normal, 1000 * v];
        for (const [name, path] of Object.entries({ ...ways, pair: ways.wave })) for (const join of name in smooth ? ["Sharp"] : ["Sharp", "Round", "Cut"]) {
          const whole = Map.groupBy(columns(run(sweep, { path, profile: profiles.soft }, { join })), line), way = d.measure(path.contours[0]);
          for (const [key, points] of whole) whole.set(key, points.map(numbers));
          for (const [start, end] of [[0, 0.07], [0, 0.312], [0, 0.65], [0, 0.999], [0.24, 0.8], [0.5, 1]]) {
            const solid = run(sweep, { path, profile: profiles.soft, start, end }, { join }), points = columns(solid);
            const known = point => {
              const own = numbers(point);
              return whole.get(line(point)).some(other => other.every((n, i) => abs(n - own[i]) < 1e-3));
            };
            const rows = points.filter(({ id, v }) => id >= 0 && min(v - start, end - v) * way.length > (name in { wave: 0, circle: 0, spiral: 0 } ? 0.01 : 60));
            const lost = rows.filter(point => !known(point)).length;
            const ends = [-1, -2].map(id => {
              const { position: [x, y], tangent: [tx, ty] } = way.at((id === -1 ? min(end, 1 - 1e-9) : start) * way.length), away = id === -1 ? 1 : -1;
              return max(...points.filter(point => point.id === id).map(({ position, normal }) => max(
                abs((position[0] - x) * tx + (position[1] - y) * ty), hypot(position[0] - x, position[1] - y) - 30,
                hypot(normal[0] - away * tx, normal[1] - away * ty, normal[2]))));
            });
            const cap = points.filter(({ id }) => id === -1).map(({ position }) => position), tip = way.at(end * way.length).position;
            const middle = [0, 1, 2].map(k => (min(...cap.map(at => at[k])) + max(...cap.map(at => at[k]))) / 2);
            const off = [hypot(middle[0] - tip[0], middle[1] - tip[1], middle[2]), abs(solid.mesh.faces.at(-1).size[1] - way.length)];
            found.push([[name, join, start, end], lost, ...ends, ...off, solid.mesh.faces.map(({ id }) => id).join()]);
          }
        }
        return found;"#,
    )
    .await;
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), (5 + 3 * 3) * 6);
    for row in rows {
        assert_eq!(row[1], 0, "{row}");
        for i in [2, 3, 4, 5] {
            assert!(row[i].as_f64().unwrap() < 1e-3, "{row}");
        }
        assert_eq!(row[6], "-1,-2,0", "{row}");
    }
}

#[tokio::test]
async fn a_closed_path_joins_its_own_end() {
    let shapes = library(
        r#"
        const { knots } = tight.soft.contours[0], before = (x, ...ys) => ys.map(y => d.knot([x, y]));
        const early = path({ closed: true, knots: [...before(200, 138), ...knots.slice(0, 4), ...before(-200, -135, -138), ...knots.slice(4), ...before(200, 135)] });
        return { ways: { ...ways, early }, profiles };"#,
    )
    .await;
    let mut bench = Bench::new().await;
    let mut tube = |way: &str, config: Value| {
        let inputs = json!({"path":shapes["ways"][way],"profile":shapes["profiles"]["round"]});
        bench.make("sweep", inputs, config)
    };
    let ring = tube("circle", json!({"curveSteps":16}));
    ring.check("ring", true, false);
    assert_eq!(ring.ids(), [0]);
    let next = |face: &Face, k: usize| face.neighbors[k].unwrap();
    let own = [2, 3, 0, 1].map(|edge| Edge { face: 0, edge });
    assert_eq!([0, 1, 2, 3].map(|k| next(ring.face(0), k)), own);
    let torus = 2. * PI * 200. * PI * 900.;
    assert!((ring.volume() / torus - 1.).abs() < 6e-3);
    for config in [json!({"end":0.999}), json!({"start":0.001})] {
        let part = tube("circle", config);
        part.check("part of a ring", true, false);
        assert_eq!(part.ids(), [-1, -2, 0]);
        let (wall, steps) = (part.face(0), [0, 31, 32, 33, 64, 65]);
        let there = [(-2, 31), (-2, 0), (0, 65), (-1, 31), (-1, 0), (0, 32)];
        assert_eq!(wall.corners.len(), 66);
        assert_eq!(
            steps.map(|k| next(wall, k)),
            there.map(|(face, edge)| Edge { face, edge })
        );
    }
    for (way, join) in [
        ("frame", "Sharp"),
        ("frame", "Round"),
        ("frame", "Cut"),
        ("early", "Sharp"),
    ] {
        let what = format!("{way} {join}");
        let solid = tube(way, json!({"join":join}));
        solid.check(&what, true, false);
        assert_eq!(solid.ids(), [0]);
        let points: BTreeSet<_> = (solid.vertices.iter())
            .map(|v| {
                let ([x, y, z], [u, t]) = (v.at(), v.uv.map(f64::from));
                [x, y, z, 100. * u, (1000. * t) % 1000.].map(|n| (n + 0.).to_bits())
            })
            .collect();
        let points: Vec<_> = points.iter().map(|p| p.map(f64::from_bits)).collect();
        assert!(points.len() > 128, "{what}");
        for [x, y, z, u, along] in &points {
            let there = [-x, -y, *z, *u, (along + 500.) % 1000.];
            let same = points.iter().any(|p| {
                let apart = |k: usize| (p[k] - there[k]).abs();
                (0..4).all(|k| apart(k) < 0.01) && apart(4).min(1000. - apart(4)) < 0.01
            });
            assert!(
                same,
                "{what}: nothing is across from {:?}",
                [x, y, z, along]
            );
        }
    }
}

#[tokio::test]
async fn bends_that_are_tighter_than_the_profile_stay_closed_and_near_the_path() {
    let mut bench = Bench::new().await;
    let shapes = library("return { round: profiles.round, bar: profiles.bar, ways: tight };").await;
    let mut turn = 0;
    for (way, line) in shapes["ways"].as_object().unwrap() {
        let folded = !["uturn", "short", "dot", "soft", "bow", "slit"].contains(&way.as_str());
        turn += 1;
        for join in ["Sharp", "Round", "Cut"] {
            for profile in ["round", "bar"] {
                turn += 1;
                let mut config = match turn % 3 {
                    0 => json!({}),
                    1 => json!({"end":0.45}),
                    _ => json!({"start":0.2,"end":0.93}),
                };
                config["join"] = json!(join);
                let what = format!("{profile} on {way} {config}");
                let inputs = json!({"path":line,"profile":shapes[profile]});
                let solid = bench.make("sweep", inputs, config);
                solid.check(&what, true, folded);
                let limit = if join == "Sharp" { 10. } else { 1. };
                let knots = line["contours"][0]["knots"].as_array().unwrap();
                let far = |k: usize| {
                    let sizes = knots.iter().map(|knot| {
                        let [at, into, out] = [k, k + 2, k + 4].map(|i| knot[i].as_f64().unwrap());
                        at.abs() + into.abs().max(out.abs())
                    });
                    sizes.fold(0., f64::max) + 37. * limit
                };
                let [x, y] = [far(0), far(1)];
                for v in &solid.vertices {
                    let [px, py, pz] = v.at().map(f64::abs);
                    assert!(px <= x && py <= y && pz <= 30.001, "{what}: {:?}", v.at());
                }
            }
        }
    }
}

#[tokio::test]
async fn tubes_in_tight_bends_cover_the_way_of_their_profile() {
    let result = library(
        r#"
        let seed = 3;
        const random = () => (seed = seed * 48271 % 2147483647) / 2147483647, tubes = [], ribbons = [];
        for (const [name, path] of Object.entries({ ...tight, bend: ways.bend, zigzag: ways.zigzag, wave: ways.wave, frame: ways.frame })) {
          if (["scribble", "back", "waves"].includes(name)) continue;
          const [contour] = path.contours, way = d.measure(contour), n = 600, line = Array.from({ length: n + 1 }, (_, i) => way.at(i / n * way.length));
          const points = columns(run(sweep, { path, profile: profiles.round }, { join: "Round" })).map(({ position }) => position);
          const low = [0, 1, 2].map(k => min(...points.map(at => at[k])) - 6), high = [0, 1, 2].map(k => max(...points.map(at => at[k])) + 6);
          let inside = 0, outside = 0, faults = 0;
          for (let i = 0; i < 160; i++) {
            const [x, y, z] = low.map((n, k) => n + (high[k] - n) * random());
            let far = Infinity, at = 0;
            line.forEach(({ position }, k) => { const gap = hypot(position[0] - x, position[1] - y); if (gap < far) far = gap, at = k; });
            const { position, tangent } = line[at], on = (x - position[0]) * tangent[0] + (y - position[1]) * tangent[1], deep = 30 - hypot(far, z);
            if (!contour.closed && (at === 0 && on < 0 || at === n && on > 0) || abs(deep) < 1.5) continue;
            let around = 0;
            for (let k = 0; k < points.length; k += 3) {
              const [a, b, c] = points.slice(k, k + 3), side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
              const [u, v, w] = [side(b, c), side(c, a), side(a, b)];
              if ((u > 0 && v > 0 && w > 0 || u < 0 && v < 0 && w < 0) && (u * a[2] + v * b[2] + w * c[2]) / (u + v + w) > z) around += u > 0 ? 1 : -1;
            }
            if (deep > 0) inside++;
            else outside++;
            if (deep > 0 ? around < 1 : around !== 0) faults++;
          }
          tubes.push([name, inside, outside, faults]);
        }
        for (const name of ["uturn", "short", "dot", "oval", "needle", "back", "slit", "triangle"]) for (const end of [0.45, 1]) {
          const points = columns(run(sweep, { path: tight[name], profile: profiles.ribbon, end })).map(({ position }) => position);
          let front = 0, back = 0;
          for (let i = 0; i < points.length; i += 3) {
            const [a, b, c] = points.slice(i, i + 3), area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            front += max(0, area), back += max(0, -area);
          }
          ribbons.push([name, end, back / front]);
        }
        return { tubes, ribbons };"#,
    )
    .await;
    let tubes = result["tubes"].as_array().unwrap();
    assert_eq!(tubes.len(), 15);
    for row in tubes {
        assert_eq!(row[3], 0, "{row}");
        assert!(
            row[1].as_i64() > Some(15) && row[2].as_i64() > Some(15),
            "{row}"
        );
    }
    for row in result["ribbons"].as_array().unwrap() {
        assert!(row[2].as_f64().unwrap() < 2e-3, "{row}");
    }
}

#[tokio::test]
async fn any_outline_fills_the_area_that_it_winds_around() {
    let result = library(
        r#"
        let seed = 1;
        const random = () => (seed = seed * 48271 % 2147483647) / 2147483647, pick = n => Math.floor(random() * n);
        const turn = (a, b, x, y) => (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        const kinds = [
          () => ({ x: 400 * random() - 200, y: 400 * random() - 200 }),
          () => ({ x: pick(7) - 3, y: pick(7) - 3 }), () => ({ x: pick(4), y: pick(4) }),
          () => ({ x: 400 * random() - 200, y: 1e-3 * random() }),
          () => ({ x: 400 * random() - 200, y: 2e-4 * random() }),
        ];
        let regions = 0, points = 0, faults = [];
        for (let round = 0; round < 300; round++) {
          const make = kinds[round % 5], whole = round % 5 === 1 || round % 5 === 2;
          const rings = Array.from({ length: 1 + pick(4) }, () => Array.from({ length: 3 + pick(9) }, make));
          const { x, y, islands } = region(rings), at = i => ({ x: x[i], y: y[i] });
          for (const { loops, triangles } of islands) {
            regions++;
            const sides = new Map(), side = (from, to, n) => sides.set(min(from, to) + "," + max(from, to), (sides.get(min(from, to) + "," + max(from, to)) ?? 0) + (from < to ? n : -n));
            for (const loop of loops) for (const { from, to } of loop) side(from, to, 1);
            for (let i = 0; i < triangles.length; i += 3) {
              const [a, b, c] = triangles.slice(i, i + 3);
              side(a, b, -1), side(b, c, -1), side(c, a, -1);
              if (turn(at(a), at(b), x[c], y[c]) < 0) faults.push([round, "turned"]);
            }
            if ([...sides.values()].some(n => n)) faults.push([round, "open"]);
          }
          for (let i = 0; i < 20; i++) {
            const p = make();
            if (whole) p.x += 0.313, p.y += 0.127;
            let near = false, winding = 0, inside = 0;
            for (const ring of rings) ring.forEach((a, i) => {
              const b = ring[(i + 1) % ring.length], area = turn(a, b, p.x, p.y);
              near ||= abs(area) <= 1e-3 * hypot(b.x - a.x, b.y - a.y);
              if (a.y <= p.y !== b.y <= p.y && area > 0 === b.y > a.y) winding += b.y > a.y ? 1 : -1;
            });
            if (near) continue;
            for (const { triangles } of islands) for (let i = 0; i < triangles.length; i += 3) {
              const [a, b, c] = triangles.slice(i, i + 3).map(at);
              if (turn(a, b, p.x, p.y) > 0 && turn(b, c, p.x, p.y) > 0 && turn(c, a, p.x, p.y) > 0) inside++;
            }
            points++;
            if (inside !== (winding ? 1 : 0)) faults.push([round, p, winding, inside]);
          }
        }
        return { regions, points, faults };"#,
    )
    .await;
    let faults = result["faults"].as_array().unwrap();
    if let Some(first) = faults.first() {
        panic!("{} faults, such as {first}", faults.len());
    }
    assert!(result["regions"].as_i64() > Some(300), "{result}");
    assert!(result["points"].as_i64() > Some(2_000), "{result}");
}

#[tokio::test]
async fn faces_and_coordinates_keep_their_identity() {
    let shapes = library("return { outlines, ways, profiles };").await;
    let mut bench = Bench::new().await;
    let names = |solid: &Solid| -> Vec<_> {
        let vertices = solid.vertices.iter();
        vertices.map(|v| (v.face, bits(v.uv))).collect()
    };
    let soft = &shapes["outlines"]["soft"];
    let mut plate = |config: Value| bench.make("extrude", json!({"path":soft}), config);
    let first = plate(json!({"depth":20}));
    for depth in [0., 1e-6, 5000.] {
        let other = plate(json!({"depth":depth}));
        assert_eq!(names(&first), names(&other));
        for (a, b) in first.vertices.iter().zip(&other.vertices) {
            assert_eq!(
                (a.position[0], a.position[1]),
                (b.position[0], b.position[1])
            );
            assert_eq!(b.position[2], a.position[2].signum() * (depth / 2.) as f32);
        }
    }
    let fine = plate(json!({"depth":20,"curveSteps":32}));
    assert!(fine.vertices.len() > first.vertices.len());
    assert_eq!(first.ids(), fine.ids());
    for (a, b) in first.faces.iter().zip(&fine.faces) {
        assert_eq!((a.id, a.size), (b.id, b.size));
    }
    let rim = [&first, &fine].map(|solid| solid.face(-1).corners.len());
    assert_eq!(rim, [4 + 4 * 16, 4 + 4 * 32]);

    let mut wheel = |sides: u32| {
        let turn = |i| f64::from(i) * 2. * PI / f64::from(sides);
        let rim: Vec<_> = (0..sides)
            .map(turn)
            .map(|a| [100. * a.cos(), 100. * a.sin()])
            .collect();
        let solid = bench.make(
            "extrude",
            json!({"path":path(&[corners(&rim, true)])}),
            json!({}),
        );
        solid.check("wheel", true, false);
        let round = solid.vertices.iter().filter(|v| v.face >= 0).all(|v| {
            let [x, y, _] = v.at().map(|n| n / 100.);
            length(minus(v.normal, [x, y, 0.])) < 1e-4
        });
        (solid.ids().len() - 2, round)
    };
    assert_eq!(
        [12, 170, 210].map(&mut wheel),
        [(12, false), (170, false), (1, true)]
    );

    let square = |x: f64, y: f64| {
        corners(
            &[[x, y], [x + 100., y], [x + 100., y + 100.], [x, y + 100.]],
            true,
        )
    };
    let mut walls = |contours: &[Value]| {
        let solid = bench.make("extrude", json!({"path":path(contours)}), json!({}));
        solid.check("squares", true, false);
        solid.ids()
    };
    assert_eq!(walls(&[square(0., 0.)]), [-1, -2, 0, 1, 2, 3]);
    let moved = corners(&[[-9., 2.], [80., -7.], [130., 90.], [5., 300.]], true);
    assert_eq!(walls(&[moved]), [-1, -2, 0, 1, 2, 3]);
    let bell =
        json!({"closed":true,"knots":[[0,100,60,0,-60,0],[-100,-50,0,60,0,0],[100,-50,0,0,0,60]]});
    assert_eq!(walls(&[bell]), [-1, -2, 1, 2]);
    let apart = walls(&[square(0., 0.), square(200., 0.)]);
    assert_eq!(apart, [-1, -2, -3, -4, 0, 1, 2, 3, 1000, 1001, 1002, 1003]);
    let bar = corners(&[[50., 40.], [150., 40.], [150., 60.], [50., 60.]], true);
    let cut: BTreeSet<_> = walls(&[square(0., 0.), bar]).into_iter().collect();
    assert_eq!(cut, [-2, -1, 0, 1, 2, 3, 4, 1000, 1001, 1002].into());

    let mut rolled = |roll: i32| -> Vec<_> {
        let (way, profile) = (&shapes["ways"]["bend"], &shapes["profiles"]["round"]);
        let inputs = json!({"path":way,"profile":profile,"rotation":roll});
        let solid = bench.make("sweep", inputs, json!({}));
        let places = solid.vertices.iter().map(|v| bits(v.position));
        places.zip(names(&solid)).collect()
    };
    assert_eq!(rolled(360), rolled(0));

    let inputs = json!({"path":shapes["ways"]["pair"],"profile":shapes["profiles"]["pipe"]});
    let tubes = bench.make("sweep", inputs, json!({}));
    assert_eq!(tubes.ids(), [0, 1000, -5, -6, 2000, 3000]);
    assert_eq!(tubes.face(-5).name, "End 2");
    let many: Vec<_> = (0..1500)
        .map(|i| f64::from(i) * PI / 750.)
        .map(|a| {
            [
                100. * a.cos() * (1. + 0.2 * (150. * a).cos()),
                100. * a.sin(),
            ]
        })
        .collect();
    let many = path(&[corners(&many, true), square(500., 0.)]);
    let solid = bench.make("extrude", json!({"path":many}), json!({}));
    solid.check("many knots", true, true);
    assert!(solid.ids().contains(&10_003) && !solid.ids().contains(&1003));
}

#[tokio::test]
async fn points_are_found_again_by_face_and_coordinates() {
    let result = library(
        r#"
        const plate = path(box(40, 30, { position: [20, 15] }), hole(box(20, 10, { position: [20, 15] })));
        const on = surfacePoints(run(extrude, { path: plate, depth: 8 }).mesh), tube = end => surfacePoints(run(sweep, { path: ways.wave, profile: profiles.round, end }).mesh);
        const [whole, half, less] = [1, 0.5, 0.35].map(tube), way = d.measure(ways.wave.contours[0]);
        const spot = whole(0, 0.25, 0.4), { position, tangent } = way.at(0.4 * way.length), along = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
        const wall = Object.keys({ 0: 0, 1: 0, 2: 0, 3: 0 }).map(id => on(Number(id), 0.25, 0.75));
        return {
          front: on(-1, 0.5, 0.1), back: on(-2, 0.25, 0.1), gap: on(-1, 0.5, 0.5), none: on(7, 0.5, 0.5), wall,
          same: [half(0, 0.25, 0.4), less(0, 0.25, 0.4)].map(found => found && JSON.stringify(found) === JSON.stringify(spot)),
          off: [hypot(spot.position[0] - position[0], spot.position[1] - position[1]), spot.position[2] - 30],
          lean: [along(spot.bitangent, [...tangent, 0]) - 1, spot.normal[2] - 1],
        };"#,
    )
    .await;
    let front = json!({"position":[20,3,4],"normal":[0,0,1],"tangent":[1,0,0],"bitangent":[0,1,0]});
    let back =
        json!({"position":[30,3,-4],"normal":[0,0,-1],"tangent":[-1,0,0],"bitangent":[0,1,0]});
    let close = |a: &Value, b: &Value| {
        for key in ["position", "normal", "tangent", "bitangent"] {
            let [a, b]: [Vec3; 2] =
                [a, b].map(|spot| serde_json::from_value(spot[key].clone()).unwrap());
            assert!(length(minus(a, b)) < 1e-5, "{key}: {a:?} {b:?}");
        }
    };
    close(&result["front"], &front);
    close(&result["back"], &back);
    assert!(result["gap"].is_null() && result["none"].is_null());
    for wall in result["wall"].as_array().unwrap() {
        assert_eq!(wall["bitangent"], json!([0, 0, 1]));
        assert_eq!(wall["position"][2], 2);
    }
    assert_eq!(result["same"], json!([true, null]));
    for (key, most) in [("off", 0.2), ("lean", 0.02)] {
        let errors: [f64; 2] = serde_json::from_value(result[key].clone()).unwrap();
        assert!(errors.iter().all(|n| n.abs() < most), "{key}: {errors:?}");
    }
}

#[tokio::test]
async fn sizes_from_tiny_to_huge_keep_the_shape() {
    let shapes = library(
        r#"
        const at = (path, scale, x = 0) => d.transform(path, [scale, 0, 0, scale, x, 0]);
        return [1, 1e-6, 1e6, 1e20].map(scale => ({ scale, plate: at(outlines.plate, scale), wave: at(ways.wave, scale), pipe: at(profiles.pipe, scale) }))
          .concat({ scale: 1, plate: at(outlines.plate, 1, 1e5), wave: at(ways.wave, 1, 1e5), pipe: profiles.pipe });"#,
    )
    .await;
    let mut bench = Bench::new().await;
    let mut seen = Vec::new();
    for shape in shapes.as_array().unwrap() {
        let scale = shape["scale"].as_f64().unwrap();
        let plate = bench.make(
            "extrude",
            json!({"path":shape["plate"]}),
            json!({"depth":50. * scale}),
        );
        let inputs = json!({"path":shape["wave"],"profile":shape["pipe"]});
        let tube = bench.make("sweep", inputs, json!({"end":0.8}));
        let what = format!("{scale}");
        plate.check(&what, true, false);
        tube.check(&what, true, false);
        seen.push([plate, tube].map(|mut solid| {
            let from = solid.vertices[0].position;
            for v in &mut solid.vertices {
                v.position = [0, 1, 2].map(|k| v.position[k] - from[k]);
            }
            solid.volume() / scale.powi(3)
        }));
    }
    for volumes in &seen {
        for (a, b) in volumes.iter().zip(&seen[0]) {
            assert!((a / b - 1.).abs() < 1e-3, "{seen:?}");
        }
    }
}

#[tokio::test]
async fn paths_without_an_area_or_a_length_leave_an_empty_surface() {
    let shapes = library("return { ...outlines, wave: ways.wave, round: profiles.round };").await;
    let mut bench = Bench::new().await;
    let line = corners(&[[0., 0.], [50., 0.]], false);
    let dot = corners(&[[5., 5.]], false);
    let still = corners(&[[5., 5.], [5., 5.], [5., 5.]], true);
    let shut = corners(&[[0., 0.], [50., 0.], [50., 0.], [20., 0.]], true);
    let none = path(&[]);
    let (wave, round) = (&shapes["wave"], &shapes["round"]);
    let mut empty = |kind: &str, inputs: Value, config: Value| {
        let what = format!("{inputs} {config}");
        let solid = bench.make(kind, inputs, config);
        assert!(
            solid.vertices.is_empty() && solid.faces.is_empty(),
            "{what}"
        );
    };
    for contours in [
        vec![],
        vec![&line],
        vec![&dot],
        vec![&still],
        vec![&shut],
        vec![&line, &still, &dot],
    ] {
        let outline = json!({ "contours": contours });
        empty("extrude", json!({ "path": outline }), json!({}));
    }
    let dots = path(&[dot.clone(), still.clone()]);
    for (way, profile) in [(&none, round), (&dots, round), (wave, &none), (wave, &dots)] {
        empty("sweep", json!({"path":way,"profile":profile}), json!({}));
    }
    for (start, end) in [
        (0., 0.),
        (1., 1.),
        (0.5, 0.5),
        (0.7, 0.2),
        (-3., -1.),
        (4., 9.),
    ] {
        let inputs = json!({"path":wave,"profile":round,"start":start,"end":end});
        empty("sweep", inputs, json!({}));
    }

    let square = corners(
        &[
            [0., 0.],
            [0., 0.],
            [50., 0.],
            [50., 50.],
            [50., 50.],
            [0., 50.],
        ],
        true,
    );
    let mixed = path(&[dot.clone(), square, line, still]);
    let solid = bench.make("extrude", json!({"path":mixed}), json!({"depth":4}));
    solid.check("mixed", true, false);
    assert!((solid.volume() - 10_000.).abs() < 1e-3);
    assert_eq!(solid.ids(), [-3, -4, 1001, 1002, 1004, 1005]);
    let solid = bench.make("sweep", json!({"path":mixed,"profile":round}), json!({}));
    solid.check("mixed way", true, true);

    let mut faces = |kind: &str, inputs: Value| {
        bench.result(kind, inputs, json!({})).unwrap()["mesh"]["faces"].clone()
    };
    let square = &shapes["square"];
    assert_eq!(
        faces("extrude", json!({"path":square,"depth":-5})),
        faces("extrude", json!({"path":square,"depth":0}))
    );
    assert_eq!(
        faces(
            "sweep",
            json!({"path":wave,"profile":round,"start":-1,"end":7})
        ),
        faces("sweep", json!({"path":wave,"profile":round}))
    );
    for (kind, inputs) in [
        ("extrude", json!({"path":square,"depth":10})),
        (
            "sweep",
            json!({"path":wave,"profile":round,"rotation":0,"start":0,"end":1}),
        ),
    ] {
        for missing in inputs.as_object().unwrap().keys() {
            let mut inputs = inputs.clone();
            inputs[missing] = Value::Null;
            let result = bench.result(kind, inputs, json!({})).unwrap();
            assert!(result["mesh"].is_null(), "{kind} {missing}");
        }
    }
    let far = path(&[corners(&[[0., 0.], [1e31, 0.], [0., 1e31]], true)]);
    let mut many = vec![dot; 17_000];
    many.push(square["contours"][0].clone());
    let steps: Vec<_> = (0..3000)
        .map(|i| [f64::from(i), f64::from(i % 2)])
        .collect();
    let stairs = path(&[corners(&steps, false)]);
    for (kind, inputs, message) in [
        (
            "extrude",
            json!({"path":path(&many)}),
            "The path has too many parts.",
        ),
        (
            "sweep",
            json!({"path":stairs,"profile":round}),
            "The surface has too many triangles.",
        ),
        ("extrude", json!({ "path": far }), "The path is too large."),
        (
            "extrude",
            json!({"path":square,"depth":1e31}),
            "The surface is too large.",
        ),
        (
            "sweep",
            json!({"path":far,"profile":round}),
            "The path is too large.",
        ),
        (
            "sweep",
            json!({"path":wave,"profile":far}),
            "The path is too large.",
        ),
    ] {
        let error = bench.result(kind, inputs, json!({})).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
    for (kind, bad) in [
        ("extrude", json!({"view":[0, 91]})),
        ("sweep", json!({"join":"Bevel"})),
        ("sweep", json!({"rotation":null})),
    ] {
        assert!(bench.result(kind, json!({}), bad.clone()).is_err(), "{bad}");
    }
}

fn part<'a>(tree: &'a Value, action: &str) -> Option<&'a Value> {
    match tree {
        Value::Object(map) => {
            if map.get("drag").is_some_and(|drag| drag["name"] == action) {
                return Some(tree);
            }
            map.values().find_map(|value| part(value, action))
        }
        Value::Array(list) => list.iter().find_map(|value| part(value, action)),
        _ => None,
    }
}

struct Hand {
    live: LiveGraph,
    graph: Graph,
}

impl Hand {
    async fn new(kind: &str, inputs: &Value, config: Value) -> Self {
        let graph = graph(kind, inputs, config);
        let live = editor().await.live(&graph).unwrap();
        let mut hand = Self { live, graph };
        hand.set(json!({}));
        hand
    }

    fn set(&mut self, patch: Value) {
        let patch: Values = serde_json::from_value(patch).unwrap();
        self.graph.nodes[0].config.extend(patch);
        self.live.update(&self.graph).unwrap();
        self.live.refresh(&["n".into()]).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
    }

    fn face(&mut self) -> Value {
        let face = look(&mut self.live, &["n".into()], None).displays["n"].clone();
        assert!(face["error"].is_null(), "{face}");
        face
    }

    fn place(&mut self, action: &str) -> Option<[f64; 2]> {
        let face = self.face();
        let inset = &part(&face, action)?["style"]["inset"];
        Some(["left", "top"].map(|side| {
            let text = inset[side].as_str().unwrap();
            text.trim_end_matches("px").parse::<f64>().unwrap() + 9.
        }))
    }

    fn slide(&mut self, action: &str, from: [f64; 2], ways: &[[f64; 2]], shift: bool) -> Value {
        let mut patch = Value::Null;
        for (i, [dx, dy]) in [[0., 0.]].iter().chain(ways).enumerate() {
            let [x, y] = [from[0] + dx, from[1] + dy].map(|n| n.clamp(0., 1.));
            let event =
                json!({"gesture":"drag","x":x,"y":y,"dx":dx,"dy":dy,"begin":i == 0,"shift":shift});
            patch = json!(self.live.ui_action("n", action, &event).unwrap());
            self.set(patch.clone());
        }
        patch
    }

    fn drag(&mut self, action: &str, from: [f64; 2], by: [f64; 2], shift: bool) -> Value {
        self.slide(action, from, &[by.map(|n| 0.4 * n), by], shift)
    }

    fn pull(&mut self, action: &str, by: [f64; 2], shift: bool) -> (Value, [f64; 2]) {
        let from = self.place(action).unwrap();
        let patch = self.drag(action, [0.5, 0.5], by.map(|n| n / 18.), shift);
        let to = self.place(action).unwrap();
        (patch, [to[0] - from[0], to[1] - from[1]])
    }
}

const MIDDLE: [f64; 2] = [0.5, 0.5];

#[tokio::test]
async fn a_pulled_end_of_a_solid_stays_under_the_pointer() {
    let shapes = library("return outlines;").await;
    let inputs = json!({"path":shapes["square"]});
    let mut hand = Hand::new("extrude", &inputs, json!({"depth":100})).await;
    let [back, front] = ["pullBack", "pullFront"].map(|part| hand.place(part).unwrap());
    let long = (front[0] - back[0]).hypot(front[1] - back[1]);
    let way = [(front[0] - back[0]) / long, (front[1] - back[1]) / long];
    for (action, side) in [("pullFront", 1.), ("pullBack", -1.)] {
        for pixels in [6., -6.] {
            hand.set(json!({"depth":100}));
            let before = hand.graph.nodes[0].config["depth"].as_f64().unwrap();
            let by = way.map(|n| side * pixels * n);
            let (patch, went) = hand.pull(action, by, false);
            let depth = patch["depth"].as_f64().unwrap();
            assert_eq!(depth > before, pixels > 0., "{patch}");
            assert_eq!(depth % 1., 0., "{patch}");
            let off = (went[0] - by[0]).hypot(went[1] - by[1]);
            assert!(off < 1., "{action}: {went:?} for {by:?}");
        }
    }
    hand.set(json!({"depth":100}));
    let (coarse, _) = hand.pull("pullFront", way.map(|n| 20. * n), false);
    hand.set(json!({"depth":100}));
    let (fine, _) = hand.pull("pullFront", way.map(|n| 20. * n), true);
    let [coarse, fine] = [coarse, fine].map(|patch| patch["depth"].as_f64().unwrap() - 100.);
    assert!((coarse / fine - 10.).abs() < 1., "{coarse} {fine}");
    let (patch, _) = hand.pull("pullFront", way.map(|n| -900. * n), false);
    assert_eq!(patch, json!({"depth":0}));
    assert_eq!(hand.drag("pullBack", MIDDLE, [0., 0.], false), json!({}));

    let mesh = hand.live.results()["n"]["mesh"].clone();
    let patch = hand.drag("look", MIDDLE, [322., 228.].map(|side| 20. / side), false);
    assert_eq!(patch["view"], json!([20, 36]));
    assert_eq!(hand.live.results()["n"]["mesh"], mesh);
    hand.set(json!({"view":[0, 0]}));
    assert_eq!(hand.place("pullFront"), None);

    let mut inputs = inputs;
    inputs["depth"] = json!(30);
    let mut hand = Hand::new("extrude", &inputs, json!({})).await;
    assert_eq!(hand.place("pullFront"), None);
}

#[tokio::test]
async fn the_ends_of_a_tube_slide_on_the_path_and_the_die_turns() {
    let shapes = library("return { ways, profiles };").await;
    let inputs = json!({"path":shapes["ways"]["straight"],"profile":shapes["profiles"]["bar"]});
    let mut hand = Hand::new("sweep", &inputs, json!({"view":[0, 90]})).await;
    let share = |patch: &Value, key: &str| patch[key].as_f64().unwrap();
    let [from, to] = ["pullStart", "pullEnd"].map(|part| hand.place(part).unwrap());
    let long = to[0] - from[0];
    assert!(long > 100. && (to[1] - from[1]).abs() < 1e-6);
    for (action, key, by, expected) in [
        ("pullEnd", "end", [-0.25 * long, 30.], 0.75),
        ("pullStart", "start", [0.4 * long, -8.], 0.4),
        ("pullStart", "start", [0.9 * long, 0.], 0.75),
        ("pullStart", "start", [-2. * long, 0.], 0.),
        ("pullEnd", "end", [2. * long, 0.], 1.),
    ] {
        let (patch, _) = hand.pull(action, by, false);
        assert!((share(&patch, key) - expected).abs() < 0.011, "{patch}");
    }
    let (patch, _) = hand.pull("pullEnd", [-0.5 * long, 0.], true);
    assert!((share(&patch, "end") - 0.95).abs() < 0.002, "{patch}");
    for (by, start, end) in [(0.2, 0.5, 0.7), (-0.2, 0.3, 0.5)] {
        hand.set(json!({"start":0.5,"end":0.5}));
        let (patch, _) = hand.pull("pullEnd", [by * long, 0.], false);
        let found = [share(&patch, "start"), share(&patch, "end")];
        assert!(
            (found[0] - start).abs() + (found[1] - end).abs() < 0.02,
            "{patch}"
        );
    }

    let mut hand = Hand::new(
        "sweep",
        &json!({"path":shapes["ways"]["wave"],"profile":shapes["profiles"]["round"]}),
        json!({}),
    )
    .await;
    let mesh = |hand: &Hand| hand.live.results()["n"]["mesh"].clone();
    let whole = mesh(&hand);
    hand.set(json!({"end":1.2,"start":-0.1}));
    assert_eq!(mesh(&hand), whole);
    hand.set(json!({"end":0.99}));
    assert_ne!(mesh(&hand), whole);
    let start = hand.place("pullStart").unwrap();
    for (end, roll) in [(0.3, 0.), (0.9, 45.), (0., 0.)] {
        hand.set(json!({"end":end,"rotation":roll,"start":0}));
        assert_eq!(hand.place("pullStart").unwrap(), start);
    }

    let mut turn = |config: Value, by: [f64; 2], shift| {
        hand.set(config);
        hand.drag("turnDie", [0.9, 0.5], by, shift)["rotation"].clone()
    };
    assert_eq!(turn(json!({"rotation":0}), [-0.4, -0.4], false), 90);
    assert_eq!(turn(json!({"rotation":20.5}), [-0.4, 0.4], false), -69);
    assert_eq!(turn(json!({"rotation":720}), [-0.4, -0.4], false), 810);
    assert_eq!(turn(json!({"rotation":0}), [0., -0.1], true), 15);

    for turns in [2., -2.] {
        hand.set(json!({"rotation":0}));
        let around: Vec<_> = (1..=9)
            .map(|step| f64::from(step) * turns * PI / 4.5)
            .map(|angle| [0.4 * angle.cos() - 0.4, -0.4 * angle.sin()])
            .collect();
        let patch = hand.slide("turnDie", [0.9, 0.5], &around, false);
        assert_eq!(patch["rotation"], 360. * turns);
    }

    let mut inputs = inputs;
    inputs["end"] = json!(0.5);
    let mut hand = Hand::new("sweep", &inputs, json!({"view":[0, 90]})).await;
    assert_eq!(hand.place("pullEnd"), None);
    let (patch, _) = hand.pull("pullStart", [long, 0.], false);
    assert!((share(&patch, "start") - 0.5).abs() < 1e-9, "{patch}");
}

fn canvases<'a>(tree: &'a Value, found: &mut Vec<&'a Value>) {
    match tree {
        Value::Object(map) => {
            found.extend(map.get("canvas").filter(|canvas| !canvas.is_null()));
            map.values().for_each(|value| canvases(value, found));
        }
        Value::Array(list) => list.iter().for_each(|value| canvases(value, found)),
        _ => {}
    }
}

#[tokio::test]
async fn both_faces_draw_whatever_arrives() {
    let shapes = library(
        r#"
        const saw = (n, far) => path(d.polyline(Array.from({ length: n }, (_, i) => [far * Math.cos(i / n * 2 * PI) * (i % 2 ? 1 : 0.4), far * Math.sin(i / n * 2 * PI) * (i % 2 ? 1 : 0.4)]), true));
        const far = path(d.polyline([[0, 0], [1e31, 0], [0, 1e31]], true));
        return {
          extrude: { ...outlines, saw: saw(700, 200), far, none: path(), line: ways.wave, tiny: d.transform(outlines.plate, [1e-9, 0, 0, 1e-9, 0, 0]) },
          sweep: {
            ...Object.fromEntries(Object.entries(ways).map(([name, path]) => [name, { path, profile: profiles.pipe }])),
            back: { path: path(d.polyline([[-200, 0], [200, 0], [-78, 0]])), profile: profiles.ribbon, rotation: 90 },
            eight: { path: ways.wave, profile: d.transform(outlines.curl, [0.2, 0, 0, 0.2, 0, 0]) },
            saw: { path: ways.circle, profile: saw(300, 60) }, dense: { path: saw(450, 200), profile: profiles.pipe },
            comb: { path: ways.circle, profile: path(d.polyline([...Array.from({ length: 80 }, (_, i) => [2 * i - 80, i % 2 ? 100 : -60]), [80, -100], [-80, -100]], true)) },
            far: { path: far, profile: profiles.round }, wide: { path: ways.wave, profile: far },
            dot: { path: path(d.polyline([[5, 5]])), profile: profiles.round }, empty: { path: ways.wave, profile: path() },
          },
        };"#,
    )
    .await;
    let blank = graph("extrude", &json!({}), json!({}));
    let mut live = editor().await.live(&blank).unwrap();
    for (kind, views) in [
        ("extrude", [[32., 24.], [90., 0.], [0., 90.]]),
        ("sweep", [[32., 24.], [0., 0.], [-90., -90.]]),
    ] {
        let shapes = shapes[kind].as_object().unwrap().iter();
        for ((name, inputs), view) in shapes.zip(views.iter().cycle()) {
            let inputs = if kind == "extrude" {
                json!({ "path": inputs })
            } else {
                inputs.clone()
            };
            live.update(&graph(kind, &inputs, json!({"view":view})))
                .unwrap();
            live.step().unwrap();
            let face = look(&mut live, &["n".into()], None).displays["n"].clone();
            assert!(face["error"].is_null(), "{kind} {name}: {}", face["error"]);
            let mut found = Vec::new();
            canvases(&face, &mut found);
            assert!(!found.is_empty(), "{kind} {name}");
            for canvas in found {
                let commands = canvas["commands"].as_array().unwrap();
                assert!(commands.len() <= 4096, "{kind} {name}");
                for d in commands.iter().filter_map(|command| command["d"].as_str()) {
                    assert!(
                        !d.is_empty() && !d.contains(['N', 'I']),
                        "{kind} {name}: {d}"
                    );
                    assert!(
                        d.matches(char::is_alphabetic).count() <= 8192,
                        "{kind} {name}"
                    );
                }
                assert!(!canvas.to_string().contains("NaN"), "{kind} {name}");
            }
        }
    }
}

const PARTS: &str = "import { readBuffer } from '@gemma/core';
export default {
    inputs: { objects: any() }, outputs: { text: string() },
    execute: ({ inputs: { objects } }) => ({ text: JSON.stringify(objects.map(({ name, geometry, placement, material }) => {
        const read = key => geometry.mesh[key] ? [...readBuffer(geometry, key)] : null;
        const row = value => value?.map(n => Math.round(n * 1000) / 1000 + 0);
        return [name, row(read('position')), row(read('normal').slice(0, 3)), row(read('uv')), row(read('color')?.slice(0, 3)),
            row(material?.tint), placement && [placement.x, placement.y, placement.z, placement.origin].map(row)];
    })) }),
}";

#[tokio::test]
async fn a_model_gives_the_same_parts_whatever_the_file_is_written_in() {
    let folder = tempfile::tempdir().unwrap();
    let save = |name: &str, bytes: &[u8]| std::fs::write(folder.path().join(name), bytes).unwrap();
    let corners: [[f32; 5]; 4] = [
        [0., 0., 0., 0., 1.],
        [1., 0., 0., 1., 1.],
        [1., 1., 0., 1., 0.],
        [0., 1., 0., 0., 0.],
    ];
    let mut quad: Vec<u8> = corners
        .iter()
        .flatten()
        .flat_map(|n| n.to_le_bytes())
        .collect();
    quad.extend([0u16, 1, 2, 0, 2, 3].iter().flat_map(|n| n.to_le_bytes()));
    save("quad.bin", &quad);
    let gltf = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [
            {"translation": [0, 0, 5], "children": [1]},
            {"name": "Quad", "mesh": 0, "scale": [2, 1, 1], "rotation": [0, 0, 0.5f64.sqrt(), 0.5f64.sqrt()]},
        ],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "indices": 2, "material": 0}]}],
        "materials": [{"alphaMode": "BLEND", "pbrMetallicRoughness": {"baseColorFactor": [0.21404, 0, 1, 0.5]}}],
        "buffers": [{"uri": "quad.bin", "byteLength": 92}],
        "bufferViews": [{"buffer": 0, "byteLength": 80, "byteStride": 20}, {"buffer": 0, "byteOffset": 80, "byteLength": 12}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 0, "byteOffset": 12, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"},
        ],
    });
    save("quad.gltf", gltf.to_string().as_bytes());
    save(
        "quad.obj",
        b"mtllib quad.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
          o Quad\nusemtl See through\nf 1/1 2/2 -2/-2 -1/-1\no Other\nf 1 2 3\n",
    );
    save("quad.mtl", b"newmtl See through\nKd 0.5 0 1\nd 0.5\n");
    let mut stl = [vec![0; 80], 1u32.to_le_bytes().to_vec()].concat();
    let numbers: [f32; 12] = [0., 0., 1., 0., 0., 0., 1., 0., 0., 1., 1., 0.];
    stl.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
    stl.extend([0, 0]);
    save("one.stl", &stl);
    save(
        "one.ply",
        b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\n\
          property uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\n\
          property list uchar int vertex_indices\nend_header\n0 0 0 255 0 51\n1 0 0 0 0 0\n1 1 0 0 0 0\n3 0 1 2\n",
    );
    let mut engine = Engine::new().unwrap();
    engine
        .register("model", library_node("model"))
        .await
        .unwrap();
    engine.register("parts", PARTS).await.unwrap();
    let mut read = |name: &str| -> Value {
        let graph: Graph = serde_json::from_value(json!({
            "nodes": [
                {"id": "model", "kind": "model", "config": {"file": folder.path().join(name)}},
                {"id": "parts", "kind": "parts"},
            ],
            "connections": [{"from": {"node": "model", "port": "objects"}, "to": {"node": "parts", "port": "objects"}}],
        }))
        .unwrap();
        let results = engine.compile(&graph).unwrap().run().unwrap();
        serde_json::from_str(results["parts"]["text"].as_str().unwrap()).unwrap()
    };
    let first = json!([0, 0, 0, 100, 0, 0, 100, 100, 0]);
    let whole = json!([
        0, 0, 0, 100, 0, 0, 100, 100, 0, 0, 0, 0, 100, 100, 0, 0, 100, 0
    ]);
    let (up, uv, tint) = (
        json!([0, 0, 1]),
        json!([0, 0, 1, 0, 1, 1, 0, 0, 1, 1, 0, 1]),
        json!([0.5, 0, 1, 0.5]),
    );
    let place = json!([[0, 2, 0], [-1, 0, 0], [0, 0, 1], [0, 0, 500]]);
    assert_eq!(
        read("quad.gltf"),
        json!([["Quad", whole, up, uv, null, tint, place]])
    );
    assert_eq!(
        read("quad.obj"),
        json!([
            ["Quad", whole, up, uv, null, tint, null],
            ["Other", first, up, null, null, tint, null]
        ])
    );
    assert_eq!(
        read("one.stl"),
        json!([[
            "one",
            [0, 0, 0, 1, 0, 0, 1, 1, 0],
            up,
            null,
            null,
            null,
            null
        ]])
    );
    assert_eq!(
        read("one.ply"),
        json!([["one", first, up, null, [1, 0, 0.2], null, null]])
    );
}

#[tokio::test]
async fn an_animation_turns_bones_and_the_parts_that_hang_on_them() {
    if !graphics() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let half = 0.5f32.sqrt();
    let numbers: Vec<f32> = [
        vec![1., 0., 0., 2., 0., 0., 1., 1., 0.],
        [1., 0., 0., 0.].repeat(3),
        vec![0., 1.],
        vec![0., 0., 0., 1., 0., 0., half, half],
        vec![
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -1., 0., 0., 1.,
        ],
    ]
    .concat();
    let mut data: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
    data.extend([0; 12]);
    std::fs::write(folder.path().join("arm.bin"), &data).unwrap();
    let view =
        |from: usize, long: usize| json!({"buffer": 0, "byteOffset": from, "byteLength": long});
    let accessor = |view: usize, count: usize, kind: &str| json!({"bufferView": view, "componentType": if view == 5 { 5121 } else { 5126 }, "count": count, "type": kind});
    let gltf = json!({
        "asset": {"version": "2.0"},
        "nodes": [
            {"name": "Bone", "translation": [1, 0, 0], "children": [1]},
            {"name": "Held", "mesh": 1},
            {"name": "Bent", "mesh": 0, "skin": 0},
        ],
        "scenes": [{"nodes": [0, 2]}],
        "meshes": [
            {"primitives": [{"attributes": {"POSITION": 0, "WEIGHTS_0": 1, "JOINTS_0": 5}}]},
            {"primitives": [{"attributes": {"POSITION": 0}}]},
        ],
        "skins": [{"joints": [0], "inverseBindMatrices": 4}],
        "animations": [{"channels": [{"sampler": 0, "target": {"node": 0, "path": "rotation"}}], "samplers": [{"input": 2, "output": 3}]}],
        "buffers": [{"uri": "arm.bin", "byteLength": data.len()}],
        "bufferViews": [view(0, 36), view(36, 48), view(84, 8), view(92, 32), view(124, 64), view(188, 12)],
        "accessors": [
            accessor(0, 3, "VEC3"), accessor(1, 3, "VEC4"), accessor(2, 2, "SCALAR"),
            accessor(3, 2, "VEC4"), accessor(4, 1, "MAT4"), accessor(5, 3, "VEC4"),
        ],
    });
    let path = folder.path().join("arm.gltf");
    std::fs::write(&path, gltf.to_string()).unwrap();
    let mut engine = Engine::new().unwrap();
    for kind in ["model", "animation"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let time = "import { number } from '@gemma/core';
export default { outputs: { time: number() }, execute: () => ({ time: 1.5 }) }";
    engine.register("time", time).await.unwrap();
    engine.register("parts", PARTS).await.unwrap();
    let mut parts = |looped: bool| -> Value {
        let graph: Graph = serde_json::from_value(json!({
            "nodes": [
                {"id": "model", "kind": "model", "config": {"file": path}},
                {"id": "time", "kind": "time"},
                {"id": "animation", "kind": "animation", "config": {"loop": looped}},
                {"id": "parts", "kind": "parts"},
            ],
            "connections": [
                {"from": {"node": "model", "port": "objects"}, "to": {"node": "animation", "port": "objects"}},
                {"from": {"node": "time", "port": "time"}, "to": {"node": "animation", "port": "time"}},
                {"from": {"node": "animation", "port": "objects"}, "to": {"node": "parts", "port": "objects"}},
            ],
        }))
        .unwrap();
        let results = engine.compile(&graph).unwrap().run().unwrap();
        serde_json::from_str(results["parts"]["text"].as_str().unwrap()).unwrap()
    };
    let (flat, up, tint) = (
        json!([100, 0, 0, 200, 0, 0, 100, 100, 0]),
        json!([0, 0, 1]),
        json!([1, 1, 1, 1]),
    );
    assert_eq!(
        parts(true),
        json!([
            [
                "Held",
                flat,
                up,
                null,
                null,
                tint,
                [
                    [0.707, 0.707, 0],
                    [-0.707, 0.707, 0],
                    [0, 0, 1],
                    [100, 0, 0]
                ]
            ],
            [
                "Bent",
                [100, 0, 0, 170.711, 70.711, 0, 29.289, 70.711, 0],
                up,
                null,
                null,
                tint,
                null
            ],
        ])
    );
    assert_eq!(
        parts(false),
        json!([
            [
                "Held",
                flat,
                up,
                null,
                null,
                tint,
                [[0, 1, 0], [-1, 0, 0], [0, 0, 1], [100, 0, 0]]
            ],
            [
                "Bent",
                [100, 0, 0, 100, 100, 0, 0, 0, 0],
                up,
                null,
                null,
                tint,
                null
            ],
        ])
    );
}
