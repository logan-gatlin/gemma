use crate::common::{graphics, library_node, node_file, refused, wire, wired};
use crate::fixture::Fixture;
use crate::hand::Hand;
use crate::shown::look;
use gemma::{Engine, Graph, MediaBuffer, Values};
use gemma_measure::{
    Vec3, length, minus,
    solid::{Edge, Face, Solid, bits},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    time::Duration,
};

const ROOT: &str = env!("GEMMA_TEST_ROOT");

fn graph(kind: &str, inputs: &Value, config: Value) -> Graph {
    let mut nodes = json!({"n":{"kind":kind,"values":config}});
    let mut wires = Vec::new();
    for (port, value) in inputs.as_object().unwrap() {
        let source = if value.is_object() { "path" } else { "fixed" };
        nodes[port] = json!({"kind":source,"values":{"value":value}});
        wires.push(wire([port, "value", "n", port]));
    }
    wired(nodes, wires)
}

async fn prepare(mut engine: Engine, kind: &str) -> Engine {
    for kind in [kind, "fixed"] {
        engine.fixture(kind, library_node(kind)).unwrap();
    }
    let source = "export default class {
            value = { contours: [] };
            static test = 'fields value:@graphics/shape.path; in value; out value:@graphics/shape.path';
            execute(row) { return row; }
        }";
    engine.fixture("path", source).unwrap();
    engine
}

async fn editor(kind: &str) -> Engine {
    let prelude = include_str!("../src/prelude.ts");
    prepare(
        Engine::for_editor(prelude, Duration::from_secs(5)).unwrap(),
        kind,
    )
    .await
}

struct Bench {
    engine: Engine,
    kind: &'static str,
}

impl Bench {
    async fn new(kind: &'static str) -> Self {
        let engine = prepare(Engine::new().unwrap(), kind).await;
        Self { engine, kind }
    }

    fn make(&mut self, inputs: Value, config: Value) -> Solid {
        let graph = graph(self.kind, &inputs, config);
        let mut plan = self.engine.compile(&graph).unwrap();
        let faces = plan.run().unwrap()["n"]["mesh"]["faces"].clone();
        let mut column = |key| match plan.read_buffer("n", "mesh", Some(key)).unwrap() {
            MediaBuffer::F32(data) => data,
            other => panic!("{other:?}"),
        };
        let columns = ["position", "normal", "uv", "face"].map(&mut column);
        let faces = serde_json::from_value(faces).unwrap();
        Solid::new(columns.each_ref().map(Vec::as_slice), faces)
    }

    fn result(&mut self, inputs: Value, config: Value) -> Result<Values, String> {
        let [inputs, config] = [inputs, config].map(|v| serde_json::from_value(v).unwrap());
        let result = self.engine.execute(self.kind, &config, &inputs);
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

async fn library(kind: &str, code: &str) -> Value {
    let mut engine = Engine::new().unwrap();
    let node = match kind {
        "" => String::new(),
        kind => format!("import {kind} from {:?};", node_file(kind)),
    };
    let source = format!(
        r#"
        import * as index from "{ROOT}/libraries/graphics/index.ts";
        import * as knots from "{ROOT}/libraries/graphics/knots.ts";
        import {{ mapped }} from "{ROOT}/libraries/graphics/drawing.ts";
        import {{ pixels }} from "{ROOT}/libraries/graphics/picture.ts";
        import {{ surfacePoints }} from "{ROOT}/libraries/scene/surface.ts";
        import {{ region }} from "{ROOT}/libraries/scene/region.ts";
        {node}
        const {{ abs, hypot, max, min, PI }} = Math;
        const d = {{ ...knots, ...index }};
        const path = (...parts) => ({{ contours: parts.flatMap(part => part.contours ?? part) }}), hole = ({{ contours: [{{ closed, knots }}] }}) =>
            ({{ closed, knots: knots.map(([x, y, ix, iy, ox, oy]) => [x, y, ox, oy, ix, iy]).reverse() }});
        const box = (width, height, more) => d.rectangle({{ width, height, ...more }});
        const disk = (width, more) => d.ellipse({{ width, height: width, ...more }});
        const outlines = {{
          square: box(300, 200), clockwise: path(hole(box(300, 200))), disk: disk(300),
          soft: box(300, 200, {{ cornerRadius: 40 }}), hexagon: d.polygon({{ width: 300, height: 200, sides: 6 }}),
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
          eight: d.polyline([[-150, -80], [150, 80], [150, -80], [-150, 80]], true),
          star: d.polyline([0, 1, 2, 3, 4].map(i => [150 * Math.sin(i * 0.8 * PI), 150 * Math.cos(i * 0.8 * PI)]), true),
          curl: d.through([[-150, -60], [120, 90], [0, 140], [-80, -120], [150, -40]], true),
          tooth: d.polyline([[-100, -100], [100, -100], [100, 100], [100, 40], [-100, 40]], true),
        }};
        const ways = {{
          straight: d.polyline([[-300, 0], [300, 0]]), wave: d.through([[-300, -100], [-100, 100], [100, -100], [300, 100]]),
          circle: disk(400), spiral: d.through(Array.from({{ length: 40 }}, (_, i) => [(90 + 6 * i) * Math.cos(i / 4), (90 + 6 * i) * Math.sin(i / 4)])),
          bend: d.polyline([[-200, -100], [100, -100], [100, 200]]), frame: box(400, 300),
          zigzag: d.polyline([[-300, -60], [-100, 100], [80, -110], [300, 80]]), pair: path(box(400, 300), d.polyline([[-50, 0], [50, 0]])),
        }};
        const uturn = (r, far, k = 0.5522847498 * r) => path({{ closed: false, knots: [d.knot([-far, r]), d.knot([0, r], [0, 0], [k, 0]), d.knot([r, 0], [0, k], [0, -k]), d.knot([0, -r], [k, 0]), d.knot([-far, -r])] }});
        const tight = {{
          uturn: uturn(10, 200), short: uturn(10, 12), dot: disk(20), oval: d.ellipse({{ width: 300, height: 30 }}),
          soft: box(400, 300, {{ cornerRadius: 10 }}), bow: d.polyline([[-200, 0], [0, 0], [1, 0.1]]),
          cramped: d.polyline([[0, 0], [8, 0], [8, 8], [16, 8], [16, 0], [200, 0]]), needle: d.polyline([[-200, 0], [0, 0], [-200, 1]]),
          back: d.polyline([[-200, 0], [0, 0], [-100, 0]]), slit: box(200, 10), triangle: d.polyline([[0, 0], [20, 0], [10, 15]], true),
          cusp: path({{ closed: false, knots: [d.knot([-100, 0], [0, 0], [300, 160]), d.knot([100, 0], [-300, 160])] }}),
          scribble: d.polyline(Array.from({{ length: 60 }}, (_, i) => [90 * Math.sin(i * i), 90 * Math.cos(3 * i * i)])),
          waves: d.through(Array.from({{ length: 30 }}, (_, i) => [12 * i - 180, i % 2 ? 40 : -40])),
        }};
        const profiles = {{
          round: disk(60), bar: box(60, 40), soft: box(60, 40, {{ cornerRadius: 10 }}),
          pipe: path(disk(60), hole(disk(40))), twin: path(disk(24, {{ position: [-18, 0] }}), disk(24, {{ position: [18, 0] }})),
          beside: disk(30, {{ position: [40, 10] }}), ribbon: d.line({{ width: 60, height: 0 }}),
        }};
        const run = (Subject, given) => {{
          const node = Object.assign(new Subject(), given);
          return node.execute(node);
        }};
        const vector = (data, i) => [data[3 * i], data[3 * i + 1], data[3 * i + 2]];
        function columns({{ mesh }}) {{
          const [position, normal, uv, face] = ["position", "normal", "uv", "face"].map(key => mesh[key]);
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
          const bytes = pixels([{{ layers: [layer] }}], {{ width: 420, height: 420 }});
          let sum = 0;
          for (let i = 3; i < bytes.length; i += 4) sum += bytes[i];
          return sum / 255;
        }};
        export default class {{
            static test = 'out result:unknown';
            execute() {{ return {{ result: (() => {{ {code} }})() }}; }}
        }};"#
    );
    engine.fixture("probe", source).unwrap();
    let none = Values::new();
    engine.execute("probe", &none, &none).unwrap()["result"].clone()
}

#[tokio::test]
async fn a_plate_with_a_hole_takes_its_faces_from_the_knots() {
    let mut bench = Bench::new("extrude").await;
    let plate = path(&[
        corners(&[[0., 0.], [40., 0.], [40., 30.], [0., 30.]], true),
        corners(&[[10., 20.], [30., 20.], [30., 10.], [10., 10.]], true),
    ]);
    let solid = bench.make(json!({"path":plate}), json!({"depth":8}));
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
async fn every_plate_is_closed_and_its_faces_know_each_other() {
    let shapes = library("", "return outlines;").await;
    let mut bench = Bench::new("extrude").await;
    for (name, outline) in shapes.as_object().unwrap() {
        for config in [
            json!({"depth":80,"curveSteps":4}),
            json!({"depth":0.01,"curveSteps":1}),
            json!({"depth":0,"curveSteps":4}),
        ] {
            let what = format!("{name} {config}");
            let solid = bench.make(json!({"path":outline}), config.clone());
            assert!(solid.vertices.len() >= 24, "{what}");
            solid.check(&what, true, config["curveSteps"] == 1);
        }
    }
}

#[tokio::test]
async fn a_bevel_stays_inside_the_star_and_the_ring() {
    let shapes = library("", "return {star: outlines.star, ring: outlines.ring};").await;
    let mut bench = Bench::new("extrude").await;
    for (name, shape) in shapes.as_object().unwrap() {
        let input = json!({"path":shape});
        let plain = bench.make(input.clone(), json!({"depth":100}));
        let bounds = |solid: &Solid| {
            [0, 1, 2].map(|k| {
                solid
                    .vertices
                    .iter()
                    .map(|v| v.at()[k])
                    .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
                        [lo.min(x), hi.max(x)]
                    })
            })
        };
        for bevel in [12, 200] {
            let body = bench.make(input.clone(), json!({"depth":100,"bevel":bevel}));
            body.check(name, true, false);
            assert_eq!(bounds(&body), bounds(&plain));
            assert!(body.volume() < plain.volume());
            let mut edges = BTreeMap::new();
            for t in body.triangles() {
                let [a, b, c] = [t[0].at(), t[1].at(), t[2].at()];
                let out = gemma_measure::cross(minus(b, a), minus(c, a));
                for (v, w) in t.iter().zip(t.iter().cycle().skip(1)) {
                    assert!(gemma_measure::dot(out, v.normal) > 0.);
                    let mut edge = [bits(v.position), bits(w.position)];
                    edge.sort();
                    *edges.entry(edge).or_insert(0) += 1;
                }
            }
            assert!(edges.values().all(|&count| count == 2));
        }
    }
}

#[tokio::test]
async fn every_tube_is_closed_and_its_faces_know_each_other() {
    let shapes = library("", "return { ways, profiles };").await;
    let mut bench = Bench::new("sweep").await;
    let mut turn = 0;
    for (way, line) in shapes["ways"].as_object().unwrap() {
        let mut volumes = BTreeMap::new();
        for (name, profile) in shapes["profiles"].as_object().unwrap() {
            for config in [
                json!({"curveSteps":8}),
                json!({"curveSteps":8,"start":0.13,"end":0.71,"rotation":30}),
            ] {
                let whole = name == "bar" && config["end"].is_null();
                turn += 1;
                let joins = ["Cut", "Round", "Sharp"].into_iter().enumerate();
                for (_, join) in joins.filter(|(i, _)| whole || turn % 3 == *i) {
                    let mut config = config.clone();
                    config["join"] = json!(join);
                    let what = format!("{name} on {way} {config}");
                    let inputs = json!({"path":line,"profile":profile});
                    let solid = bench.make(inputs, config.clone());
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
async fn a_plate_covers_what_paint_fills() {
    let rows = library("extrude", "return Object.entries(outlines).map(([name, path]) =>
        [name, facing(run(extrude, { path, curveSteps: 32 })), covered({ path, fill: [0, 0, 0, 1] })]);");
    covers_what_paint_covers(&rows.await);
}

fn covers_what_paint_covers(rows: &Value) {
    let rows = rows.as_array().unwrap();
    assert!(rows.len() >= 15);
    for row in rows {
        let [own, paint] = [1, 2].map(|i| row[i].as_f64().unwrap());
        assert!((own - paint).abs() < 2. + 1e-3 * paint, "{row}");
    }
}

#[tokio::test]
async fn a_tube_covers_what_paint_strokes() {
    let result = library(
        "sweep", r#"
        const black = [0, 0, 0, 1], stroke = { paint: black, width: 40, cap: "Flat", dash: [], offset: 0 };
        const lines = {
          bend: ways.bend, zigzag: d.polyline([[-190, -60], [-60, 90], [50, -90], [190, 60]]), frame: box(300, 200),
          spike: d.polyline([[-150, -60], [120, -60], [-100, 125]]),
          leaf: path({ closed: true, knots: [d.knot([-150, 0], [110, 45], [110, -45]), d.knot([150, 0], [-110, -45], [-110, 45])] }),
          needle: d.polyline([[-150, -30], [150, -30], [-145.4, 22]]), wave: d.through([[-180, -60], [-60, 60], [60, -60], [180, 60]]),
        };
        const profile = d.line({ width: 40, height: 0 });
        return Object.entries(lines).flatMap(([name, path]) => Object.keys({ Sharp: 0, Round: 0, Cut: 0 }).map(join =>
          [name + " " + join, facing(run(sweep, { path: mapped(path, [0.9, 0, 0, 0.9, 0, 0]), profile, curveSteps: 32, join })),
            covered({ path: mapped(path, [0.9, 0, 0, 0.9, 0, 0]), stroke: { ...stroke, join } })]));
"#,
    )
    .await;
    covers_what_paint_covers(&result);
    let area = |name: &str| {
        let rows = result.as_array().unwrap();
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
        "sweep", r#"
        function sides({ contours: [contour] }) {
          const { knots } = contour, whole = d.segments(contour).every(d.straight);
          return whole ? knots.map((knot, i) => d.ruler({ closed: false, knots: [knot, knots[(i + 1) % knots.length]] })) : [d.ruler(contour)];
        }
        const found = [], kept = at => {
          const known = new Map();
          return s => {
            if (!known.has(s)) known.set(s, at(s));
            return known.get(s);
          };
        };
        for (const name of ["straight", "wave", "circle", "spiral"]) for (const kind of ["round", "bar"]) for (const roll of [0, 90, 37, -400]) {
          const [start, end] = found.length % 5 % 2 ? [0, 1] : [0.21, 0.64];
          const way = d.ruler(ways[name].contours[0]), parts = sides(profiles[kind]), angle = roll * PI / 180;
          const onWay = kept(way.at), onParts = parts.map(part => kept(part.at));
          const turn = ([x, y]) => [x * Math.cos(angle) - y * Math.sin(angle), x * Math.sin(angle) + y * Math.cos(angle)];
          let off = 0, lean = 0, low = 1, high = 0;
          for (const { position, normal, u, v, id } of columns(run(sweep, { path: ways[name], profile: profiles[kind], rotation: roll, start, end }))) {
            if (id < 0) continue;
            const { position: [x, y], tangent: [tx, ty] } = onWay(v * way.length), at = onParts[id](u * parts[id].length);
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
        "sweep", r#"
        const smooth = { straight: 0, wave: 0, circle: 0, spiral: 0, pair: 0 };
        const found = [], line = ({ id, u }) => id + " " + u, numbers = ({ position, normal, v }) => [...position, ...normal, 1000 * v];
        for (const [name, path] of Object.entries({ ...ways, pair: ways.wave })) for (const join of name in smooth ? ["Sharp"] : ["Sharp", "Round", "Cut"]) {
          const whole = Map.groupBy(columns(run(sweep, { path, profile: profiles.soft, join })), line), way = d.ruler(path.contours[0]);
          for (const [key, points] of whole) whole.set(key, points.map(numbers).sort((a, b) => a[6] - b[6]));
          for (const [start, end] of [[0, 0.07], [0, 0.312], [0, 0.65], [0, 0.999], [0.24, 0.8], [0.5, 1]]) {
            const solid = run(sweep, { path, profile: profiles.soft, start, end, join }), points = columns(solid);
            const known = point => {
              const own = numbers(point), others = whole.get(line(point));
              let low = 0, high = others.length;
              while (low < high) {
                const middle = low + high >> 1;
                if (others[middle][6] > own[6] - 1e-3) high = middle;
                else low = middle + 1;
              }
              for (; low < others.length && others[low][6] < own[6] + 1e-3; low++) if (others[low].every((n, i) => abs(n - own[i]) < 1e-3)) return true;
              return false;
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
        "", r#"
        const { knots } = tight.soft.contours[0], before = (x, ...ys) => ys.map(y => d.knot([x, y]));
        const early = path({ closed: true, knots: [...before(200, 138), ...knots.slice(0, 4), ...before(-200, -135, -138), ...knots.slice(4), ...before(200, 135)] });
        return { ways: { ...ways, early }, profiles };"#,
    )
    .await;
    let mut bench = Bench::new("sweep").await;
    let mut tube = |way: &str, config: Value| {
        let inputs = json!({"path":shapes["ways"][way],"profile":shapes["profiles"]["round"]});
        bench.make(inputs, config)
    };
    let ring = tube("circle", json!({"curveSteps":16}));
    ring.check("ring", true, false);
    assert_eq!(ring.ids(), [0]);
    let next = |face: &Face, k: usize| face.neighbors[k].unwrap();
    let own = [2, 3, 0, 1].map(|edge| Edge { face: 0, edge });
    assert_eq!([0, 1, 2, 3].map(|k| next(ring.face(0), k)), own);
    let torus = 2. * PI * 200. * PI * 900.;
    assert!((ring.volume() / torus - 1.).abs() < 6e-3);
    for (end, share) in [("end", 0.999), ("start", 0.001)] {
        let part = tube("circle", json!({end:share,"curveSteps":8}));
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
        let solid = tube(way, json!({"join":join,"curveSteps":8}));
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
    let mut bench = Bench::new("sweep").await;
    let shapes = library(
        "",
        "return { round: profiles.round, bar: profiles.bar, ways: tight };",
    )
    .await;
    let mut turn = 0;
    for (way, line) in shapes["ways"].as_object().unwrap() {
        let folded = !["uturn", "short", "dot", "soft", "bow", "slit"].contains(&way.as_str());
        turn += 1;
        for join in ["Sharp", "Round", "Cut"] {
            for profile in ["round", "bar"] {
                turn += 1;
                let mut config = match turn % 3 {
                    0 => json!({"curveSteps":8}),
                    1 => json!({"curveSteps":8,"end":0.45}),
                    _ => json!({"curveSteps":8,"start":0.2,"end":0.93}),
                };
                config["join"] = json!(join);
                let what = format!("{profile} on {way} {config}");
                let inputs = json!({"path":line,"profile":shapes[profile]});
                let solid = bench.make(inputs, config);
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
        "sweep", r#"
        let seed = 3;
        const random = () => (seed = seed * 48271 % 2147483647) / 2147483647, tubes = [], ribbons = [];
        for (const [name, path] of Object.entries({ ...tight, bend: ways.bend, zigzag: ways.zigzag, wave: ways.wave, frame: ways.frame })) {
          if (["scribble", "back", "waves"].includes(name)) continue;
          const [contour] = path.contours, way = d.ruler(contour), n = 600, line = Array.from({ length: n + 1 }, (_, i) => way.at(i / n * way.length));
          const points = columns(run(sweep, { path, profile: profiles.round, join: "Round" })).map(({ position }) => position);
          const low = [0, 1, 2].map(k => min(...points.map(at => at[k])) - 6), high = [0, 1, 2].map(k => max(...points.map(at => at[k])) + 6);
          const triangles = Array.from({ length: points.length / 3 }, (_, k) => points.slice(3 * k, 3 * k + 3));
          let inside = 0, outside = 0, faults = 0;
          for (let i = 0; i < 160; i++) {
            const [x, y, z] = low.map((n, k) => n + (high[k] - n) * random());
            let far = Infinity, at = 0;
            line.forEach(({ position }, k) => { const gap = (position[0] - x) ** 2 + (position[1] - y) ** 2; if (gap < far) far = gap, at = k; });
            const { position, tangent } = line[at], on = (x - position[0]) * tangent[0] + (y - position[1]) * tangent[1], deep = 30 - Math.sqrt(far + z * z);
            if (!contour.closed && (at === 0 && on < 0 || at === n && on > 0) || abs(deep) < 1.5) continue;
            let around = 0;
            const side = (p, q) => (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
            for (const [a, b, c] of triangles) {
              if (a[0] > x && b[0] > x && c[0] > x || a[0] < x && b[0] < x && c[0] < x) continue;
              const u = side(b, c), v = side(c, a), w = side(a, b);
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
        "", r#"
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

fn names(solid: &Solid) -> Vec<(i64, [u32; 2])> {
    let vertices = solid.vertices.iter();
    vertices.map(|v| (v.face, bits(v.uv))).collect()
}

#[tokio::test]
async fn faces_and_coordinates_of_a_plate_keep_their_identity() {
    let soft = library("", "return outlines.soft;").await;
    let mut bench = Bench::new("extrude").await;
    let mut plate = |config: Value| bench.make(json!({"path":soft}), config);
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
        let solid = bench.make(json!({"path":path(&[corners(&rim, true)])}), json!({}));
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
        let solid = bench.make(json!({"path":path(contours)}), json!({}));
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
    let solid = bench.make(json!({"path":many}), json!({}));
    solid.check("many knots", true, true);
    assert!(solid.ids().contains(&10_003) && !solid.ids().contains(&1003));
}

#[tokio::test]
async fn faces_and_coordinates_of_a_tube_keep_their_identity() {
    let shapes = library("", "return { ways, profiles };").await;
    let mut bench = Bench::new("sweep").await;
    let mut rolled = |roll: i32| -> Vec<_> {
        let (way, profile) = (&shapes["ways"]["bend"], &shapes["profiles"]["round"]);
        let inputs = json!({"path":way,"profile":profile,"rotation":roll});
        let solid = bench.make(inputs, json!({}));
        let places = solid.vertices.iter().map(|v| bits(v.position));
        places.zip(names(&solid)).collect()
    };
    assert_eq!(rolled(360), rolled(0));

    let inputs = json!({"path":shapes["ways"]["pair"],"profile":shapes["profiles"]["pipe"]});
    let tubes = bench.make(inputs, json!({}));
    assert_eq!(tubes.ids(), [0, 1000, -5, -6, 2000, 3000]);
    assert_eq!(tubes.face(-5).name, "End 2");
}

#[tokio::test]
async fn points_of_a_plate_are_found_again_by_face_and_coordinates() {
    let result = library(
        "extrude", r#"
        const plate = path(box(40, 30, { position: [20, 15] }), hole(box(20, 10, { position: [20, 15] })));
        const on = surfacePoints(run(extrude, { path: plate, depth: 8 }).mesh);
        const wall = Object.keys({ 0: 0, 1: 0, 2: 0, 3: 0 }).map(id => on(Number(id), 0.25, 0.75));
        return {
          front: on(-1, 0.5, 0.1), back: on(-2, 0.25, 0.1), gap: on(-1, 0.5, 0.5), none: on(7, 0.5, 0.5), wall,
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
}

#[tokio::test]
async fn points_of_a_tube_are_found_again_by_face_and_coordinates() {
    let result = library(
        "sweep", r#"
        const tube = end => surfacePoints(run(sweep, { path: ways.wave, profile: profiles.round, end }).mesh);
        const [whole, half, less] = [1, 0.5, 0.35].map(tube), way = d.ruler(ways.wave.contours[0]);
        const spot = whole(0, 0.25, 0.4), { position, tangent } = way.at(0.4 * way.length), along = (a, b) => a.reduce((sum, n, i) => sum + n * b[i], 0);
        return {
          same: [half(0, 0.25, 0.4), less(0, 0.25, 0.4)].map(found => found && JSON.stringify(found) === JSON.stringify(spot)),
          off: [hypot(spot.position[0] - position[0], spot.position[1] - position[1]), spot.position[2] - 30],
          lean: [along(spot.bitangent, [...tangent, 0]) - 1, spot.normal[2] - 1],
        };"#,
    )
    .await;
    assert_eq!(result["same"], json!([true, null]));
    for (key, most) in [("off", 0.2), ("lean", 0.02)] {
        let errors: [f64; 2] = serde_json::from_value(result[key].clone()).unwrap();
        assert!(errors.iter().all(|n| n.abs() < most), "{key}: {errors:?}");
    }
}

async fn keeps_its_shape_at_every_size(kind: &'static str, code: &str, config: Value) {
    let shapes = library("", &format!(
        "const at = (path, scale, x = 0) => mapped(path, [scale, 0, 0, scale, x, 0]), make = (scale, x) => ({{ scale, inputs: {code} }});
        return [...[1, 1e-6, 1e6, 1e20].map(scale => make(scale, 0)), make(1, 1e5)];"
    ))
    .await;
    let mut bench = Bench::new(kind).await;
    let mut seen = Vec::new();
    for shape in shapes.as_array().unwrap() {
        let scale = shape["scale"].as_f64().unwrap();
        let mut solid = bench.make(shape["inputs"].clone(), config.clone());
        solid.check(&format!("{scale}"), true, false);
        let from = solid.vertices[0].position;
        for v in &mut solid.vertices {
            v.position = [0, 1, 2].map(|k| v.position[k] - from[k]);
        }
        seen.push(solid.volume() / scale.powi(3));
    }
    assert!(
        seen.iter()
            .all(|volume| (volume / seen[0] - 1.).abs() < 1e-3),
        "{seen:?}"
    );
}

#[tokio::test]
async fn a_plate_from_tiny_to_huge_keeps_its_shape() {
    let code = "{ path: at(outlines.plate, scale, x), depth: 50 * scale }";
    keeps_its_shape_at_every_size("extrude", code, json!({})).await;
}

#[tokio::test]
async fn a_tube_from_tiny_to_huge_keeps_its_shape() {
    let code = "{ path: at(ways.wave, scale, x), profile: at(profiles.pipe, scale) }";
    keeps_its_shape_at_every_size("sweep", code, json!({"end":0.8})).await;
}

fn refuses(bench: &mut Bench, large: &[(Value, &str)], wrong: &[Value]) {
    for (inputs, message) in large {
        let error = bench.result(inputs.clone(), json!({})).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
    for config in wrong {
        let said = refused(&mut bench.engine, bench.kind, config);
        assert_ne!(said, "", "{config}");
    }
}

#[tokio::test]
async fn a_path_without_an_area_leaves_an_empty_plate() {
    let square = library("", "return outlines.square;").await;
    let mut bench = Bench::new("extrude").await;
    let line = corners(&[[0., 0.], [50., 0.]], false);
    let dot = corners(&[[5., 5.]], false);
    let still = corners(&[[5., 5.], [5., 5.], [5., 5.]], true);
    let shut = corners(&[[0., 0.], [50., 0.], [50., 0.], [20., 0.]], true);
    let mut empty = |inputs: Value| {
        let what = inputs.to_string();
        let solid = bench.make(inputs, json!({}));
        assert!(
            solid.vertices.is_empty() && solid.faces.is_empty(),
            "{what}"
        );
    };
    for contours in [vec![], vec![&still], vec![&shut], vec![&line, &still, &dot]] {
        let outline = json!({ "contours": contours });
        empty(json!({ "path": outline }));
    }

    let doubled = corners(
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
    let open = path(&[line.clone(), dot.clone()]);
    let mixed = path(&[dot.clone(), doubled, line, still]);
    let solid = bench.make(json!({"path":mixed}), json!({"depth":4}));
    solid.check("mixed", true, false);
    assert!((solid.volume() - 10_000.).abs() < 1e-3);
    assert_eq!(solid.ids(), [-3, -4, 1001, 1002, 1004, 1005]);

    let faces = |bench: &mut Bench, depth: i32| {
        let inputs = json!({"path":square,"depth":depth});
        bench.result(inputs, json!({})).unwrap()["mesh"]["faces"].clone()
    };
    assert_eq!(faces(&mut bench, -5), faces(&mut bench, 0));
    let far = path(&[corners(&[[0., 0.], [1e31, 0.], [0., 1e31]], true)]);
    let mut many = vec![dot; 17_000];
    many.push(square["contours"][0].clone());
    refuses(
        &mut bench,
        &[
            (json!({"path":open}), "The path is open"),
            (json!({"path":path(&many)}), "The path has too many parts"),
            (json!({"path":far}), "The path is too large"),
            (
                json!({"path":square,"depth":1e31}),
                "The surface is too large",
            ),
        ],
        &[],
    );
}

#[tokio::test]
async fn a_path_without_a_length_leaves_an_empty_tube() {
    let shapes = library("", "return { wave: ways.wave, round: profiles.round };").await;
    let mut bench = Bench::new("sweep").await;
    let dot = corners(&[[5., 5.]], false);
    let still = corners(&[[5., 5.], [5., 5.], [5., 5.]], true);
    let none = path(&[]);
    let (wave, round) = (&shapes["wave"], &shapes["round"]);
    let mut empty = |inputs: Value| {
        let what = inputs.to_string();
        let solid = bench.make(inputs, json!({}));
        assert!(
            solid.vertices.is_empty() && solid.faces.is_empty(),
            "{what}"
        );
    };
    let dots = path(&[dot.clone(), still.clone()]);
    for (way, profile) in [(&none, round), (&dots, round), (wave, &none), (wave, &dots)] {
        empty(json!({"path":way,"profile":profile}));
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
        empty(inputs);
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
    let mixed = path(&[dot, square, still]);
    let solid = bench.make(json!({"path":mixed,"profile":round}), json!({}));
    solid.check("mixed way", true, true);

    let faces = |bench: &mut Bench, start: i32, end: i32| {
        let inputs = json!({"path":wave,"profile":round,"start":start,"end":end});
        bench.result(inputs, json!({})).unwrap()["mesh"]["faces"].clone()
    };
    assert_eq!(faces(&mut bench, -1, 7), faces(&mut bench, 0, 1));
    let far = path(&[corners(&[[0., 0.], [1e31, 0.], [0., 1e31]], true)]);
    let steps: Vec<_> = (0..3000)
        .map(|i| [f64::from(i), f64::from(i % 2)])
        .collect();
    let stairs = path(&[corners(&steps, false)]);
    refuses(
        &mut bench,
        &[
            (
                json!({"path":stairs,"profile":round}),
                "The surface has too many triangles",
            ),
            (json!({"path":far,"profile":round}), "The path is too large"),
            (json!({"path":wave,"profile":far}), "The path is too large"),
        ],
        &[json!({"join":"Bevel"}), json!({"rotation":null})],
    );
}

async fn hand(kind: &str, inputs: &Value, config: Value) -> Hand {
    Hand::new(editor(kind).await, graph(kind, inputs, config))
}

fn pull(hand: &mut Hand, grip: usize, by: [f64; 2]) -> Value {
    hand.pull(grip, &[by.map(|n| 0.4 * n), by])
}

#[tokio::test]
async fn a_pulled_end_of_a_solid_stays_under_the_pointer() {
    let shapes = library("", "return outlines;").await;
    let inputs = json!({"path":shapes["square"]});
    let mut solid = hand("extrude", &inputs, json!({"depth":100})).await;
    let (back, front) = (1, 2);
    let grips = solid.grips("drag");
    let [a, b] = [back, front].map(|i| grips[i].1);
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let way = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    for (grip, side) in [(front, 1.), (back, -1.)] {
        for pixels in [6., -6.] {
            solid.set(json!({"depth":100}));
            let by = way.map(|n| side * pixels * n);
            let patch = pull(&mut solid, grip, by);
            let to = solid.grips("drag")[grip].1;
            let went = [0, 1].map(|i| to[i] - grips[grip].1[i]);
            let depth = patch["depth"].as_f64().unwrap();
            assert_eq!(depth > 100., pixels > 0., "{patch}");
            assert_eq!(depth % 1., 0., "{patch}");
            let off = (went[0] - by[0]).hypot(went[1] - by[1]);
            assert!(off < 1., "{grip}: {went:?} for {by:?}");
        }
    }
    let patch = pull(&mut solid, front, way.map(|n| -900. * n));
    assert_eq!(patch, json!({"depth":0}));
    assert_eq!(solid.pull(back, &[]), json!({}));

    let mesh = solid.output("mesh").clone();
    let patch = solid.pull(0, &[[20., 20.]]);
    assert_eq!(patch, json!({}));
    assert_eq!(*solid.output("mesh"), mesh);
    solid.pull(0, &[[20. / 0.6, -60.]]);
    assert_eq!(solid.grips("drag").len(), 1);

    let mut inputs = inputs;
    inputs["depth"] = json!(30);
    let mut solid = hand("extrude", &inputs, json!({})).await;
    assert_eq!(solid.grips("drag").len(), 1);
}

#[tokio::test]
async fn the_ends_of_a_tube_slide_on_the_path_and_the_die_turns() {
    let shapes = library("", "return { ways, profiles };").await;
    let inputs = json!({"path":shapes["ways"]["straight"],"profile":shapes["profiles"]["bar"]});
    let mut tube = hand("sweep", &inputs, json!({})).await;
    tube.pull(0, &[[32. / 0.6, 110.]]);
    let share = |tube: &Hand, key: &str| tube.saved(key).as_f64().unwrap();
    let (start, end) = (1, 2);
    let grips = tube.grips("drag");
    let [from, to] = [start, end].map(|i| grips[i].1);
    let long = to[0] - from[0];
    assert!(long > 100. && (to[1] - from[1]).abs() < 1e-6, "{grips:?}");
    for (grip, key, by, expected) in [
        (end, "end", [-0.25 * long, 30.], 0.75),
        (start, "start", [0.4 * long, -8.], 0.4),
        (start, "start", [0.9 * long, 0.], 0.75),
        (start, "start", [-2. * long, 0.], 0.),
        (end, "end", [2. * long, 0.], 1.),
    ] {
        let patch = pull(&mut tube, grip, by);
        assert!((share(&tube, key) - expected).abs() < 0.011, "{patch}");
    }
    for (by, low, high) in [(0.2, 0.5, 0.7), (-0.2, 0.3, 0.5)] {
        tube.set(json!({"start":0.5,"end":0.5}));
        let patch = pull(&mut tube, start, [by * long, 0.]);
        let found = [share(&tube, "start"), share(&tube, "end")];
        assert!(
            (found[0] - low).abs() + (found[1] - high).abs() < 0.02,
            "{patch}"
        );
    }

    let wave = json!({"path":shapes["ways"]["wave"],"profile":shapes["profiles"]["round"]});
    let mut tube = hand("sweep", &wave, json!({})).await;
    let whole = tube.output("mesh").clone();
    tube.set(json!({"end":1.2,"start":-0.1}));
    assert_eq!(*tube.output("mesh"), whole);
    tube.set(json!({"end":0.99}));
    assert_ne!(*tube.output("mesh"), whole);
    let first = tube.grips("drag")[start].1;
    for (end, roll) in [(0.3, 0.), (0.9, 45.), (0., 0.)] {
        tube.set(json!({"end":end,"rotation":roll,"start":0}));
        assert_eq!(tube.grips("drag")[start].1, first);
    }

    let arm = 24.;
    let mut turn = |from: f64, ways: &[[f64; 2]]| {
        tube.set(json!({"rotation":from}));
        let grips = tube.grips("drag");
        let (name, [x, y]) = grips.last().unwrap();
        tube.drag(name, [x + arm, *y], ways)["rotation"].clone()
    };
    assert_eq!(turn(0., &[[-arm, -arm]]), 90);
    assert_eq!(turn(20.5, &[[-arm, arm]]), -69);
    assert_eq!(turn(720., &[[-arm, -arm]]), 810);
    for turns in [2., -2.] {
        let around: Vec<_> = (1..=9)
            .map(|step| f64::from(step) * turns * PI / 4.5)
            .map(|angle| [arm * angle.cos() - arm, -arm * angle.sin()])
            .collect();
        assert_eq!(turn(0., &around), 360. * turns);
    }

    let mut inputs = inputs;
    inputs["end"] = json!(0.5);
    let mut tube = hand("sweep", &inputs, json!({})).await;
    tube.pull(0, &[[32. / 0.6, 110.]]);
    assert_eq!(tube.grips("drag").len(), 3);
    let patch = pull(&mut tube, start, [long, 0.]);
    assert_eq!(patch, json!({"start":0.5}));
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

async fn draws_whatever_arrives(kind: &str, code: &str, views: [[f64; 2]; 3]) {
    let shapes = library("", &format!(
        "const saw = (n, far) => d.polyline(Array.from({{ length: n }}, (_, i) => [far * Math.cos(i / n * 2 * PI) * (i % 2 ? 1 : 0.4), far * Math.sin(i / n * 2 * PI) * (i % 2 ? 1 : 0.4)]), true);
        const far = d.polyline([[0, 0], [1e31, 0], [0, 1e31]], true);
        return {code};"
    ))
    .await;
    let mut hand = hand(kind, &json!({}), json!({})).await;
    let mut previous = [32., 24.];
    for ((name, inputs), view) in shapes
        .as_object()
        .unwrap()
        .iter()
        .zip(views.into_iter().cycle())
    {
        let [x, y] = previous;
        hand.pull(0, &[[(x - view[0]) / 0.6, (view[1] - y) / 0.6]]);
        previous = view;
        hand.live.update(&graph(kind, inputs, json!({}))).unwrap();
        hand.live.step().unwrap();
        let face = look(&mut hand.live, &["n".into()], None).displays["n"].clone();
        assert!(face["error"].is_null(), "{name}: {}", face["error"]);
        let mut found = Vec::new();
        canvases(&face, &mut found);
        assert!(!found.is_empty(), "{name}");
        for canvas in found {
            let commands = canvas["commands"].as_array().unwrap();
            assert!(commands.len() <= 4096, "{name}");
            for d in commands.iter().filter_map(|command| command["d"].as_str()) {
                assert!(!d.is_empty() && !d.contains(['N', 'I']), "{name}: {d}");
                assert!(d.matches(char::is_alphabetic).count() <= 8192, "{name}");
            }
            assert!(!canvas.to_string().contains("NaN"), "{name}");
        }
    }
}

#[tokio::test]
async fn the_face_of_a_plate_draws_whatever_arrives() {
    let code = "Object.fromEntries(Object.entries({ ...outlines, saw: saw(700, 200), far, none: path(), line: ways.wave, tiny: mapped(outlines.plate, [1e-9, 0, 0, 1e-9, 0, 0]) }).map(([name, path]) => [name, { path }]))";
    draws_whatever_arrives("extrude", code, [[32., 24.], [90., 0.], [0., 90.]]).await;
}

#[tokio::test]
async fn the_face_of_a_tube_draws_whatever_arrives() {
    let code = "{
            ...Object.fromEntries(Object.entries(ways).map(([name, path]) => [name, { path, profile: profiles.pipe }])),
            back: { path: d.polyline([[-200, 0], [200, 0], [-78, 0]]), profile: profiles.ribbon, rotation: 90 },
            eight: { path: ways.wave, profile: mapped(outlines.curl, [0.2, 0, 0, 0.2, 0, 0]) },
            saw: { path: ways.circle, profile: saw(300, 60) }, dense: { path: saw(450, 200), profile: profiles.pipe },
            comb: { path: ways.circle, profile: d.polyline([...Array.from({ length: 80 }, (_, i) => [2 * i - 80, i % 2 ? 100 : -60]), [80, -100], [-80, -100]], true) },
            far: { path: far, profile: profiles.round }, wide: { path: ways.wave, profile: far },
            dot: { path: d.polyline([[5, 5]]), profile: profiles.round }, empty: { path: ways.wave, profile: path() },
          }";
    draws_whatever_arrives("sweep", code, [[32., 24.], [0., 0.], [-90., -90.]]).await;
}

const IDENTITY: [[i32; 3]; 4] = [[1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, 0]];
const PARTS: &str = "export default class {
    static test = 'in objects:unknown[]; out text:string';
    execute({ objects }) { return { text: JSON.stringify(objects.map(({ name, geometry, placement, material }) => {
        const read = key => geometry[key] ? [...geometry[key]] : null;
        const row = value => value?.map(n => Math.round(n * 1000) / 1000 + 0);
        return [name, row(read('position')), row(read('normal').slice(0, 3)), row(read('uv')), row(read('color')?.slice(0, 3)),
            row(material?.tint), [placement.x, placement.y, placement.z, placement.origin].map(row)];
    })) }; }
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
          property ushort red\nproperty ushort green\nproperty ushort blue\nelement face 1\n\
          property list uchar int vertex_indices\nend_header\n0 0 0 65535 0 13107\n1 0 0 0 0 0\n1 1 0 0 0 0\n3 0 1 2\n",
    );
    let mut engine = Engine::new().unwrap();
    engine
        .register("model", library_node("model"))
        .await
        .unwrap();
    engine.fixture("parts", PARTS).unwrap();
    let mut read = |name: &str| -> Value {
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "model":{"kind":"model","values":{"file":folder.path().join(name)}},
            "parts":{"kind":"parts","inputs":{"objects":"model.objects"}}
        }}))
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
            ["Quad", whole, up, uv, null, tint, IDENTITY],
            ["Other", first, up, null, null, tint, IDENTITY]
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
            IDENTITY
        ]])
    );
    assert_eq!(
        read("one.ply"),
        json!([["one", first, up, null, [1, 0, 0.2], null, IDENTITY]])
    );
}

#[tokio::test]
async fn a_model_keeps_the_pictures_that_make_it_dull_shiny_and_bumpy() {
    let folder = tempfile::tempdir().unwrap();
    let save = |name: &str, bytes: &[u8]| std::fs::write(folder.path().join(name), bytes).unwrap();
    let picture = |name: &str, colors: [[u8; 3]; 2]| {
        let image = image::RgbImage::from_raw(2, 1, colors.concat()).unwrap();
        image.save(folder.path().join(name)).unwrap();
    };
    picture("mixed.png", [[9, 100, 0], [80, 200, 0]]);
    picture("bumps.png", [[128, 128, 255], [168, 128, 225]]);
    let corners: [f32; 15] = [0., 0., 0., 1., 0., 0., 1., 1., 0., 0., 1., 1., 1., 1., 0.];
    let bytes: Vec<u8> = corners.iter().flat_map(|n| n.to_le_bytes()).collect();
    save("one.bin", &bytes);
    let wide = json!({"KHR_texture_transform": {"scale": [4, 4]}});
    let mixed = json!({"index": 0});
    let gltf = json!({
        "asset": {"version": "2.0"},
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [
            {"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 0},
            {"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 1},
            {"attributes": {"POSITION": 0}, "material": 0},
        ]}],
        "materials": [
            {"normalTexture": {"index": 1, "scale": 2}, "pbrMetallicRoughness": {"metallicRoughnessTexture": mixed, "roughnessFactor": 0.5}},
            {"normalTexture": {"index": 1, "extensions": wide}, "pbrMetallicRoughness": {"baseColorTexture": mixed, "metallicRoughnessTexture": {"index": 0, "extensions": wide}}},
        ],
        "textures": [{"source": 0}, {"source": 1}],
        "images": [{"uri": "mixed.png"}, {"uri": "bumps.png"}],
        "buffers": [{"uri": "one.bin", "byteLength": 60}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}, {"buffer": 0, "byteOffset": 36, "byteLength": 24}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"},
            {"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"},
        ],
    });
    save("one.gltf", gltf.to_string().as_bytes());
    std::fs::create_dir(folder.path().join("models")).unwrap();
    save(
        "models/one.obj",
        b"mtllib one.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nusemtl Bumpy\nf 1/1 2/2 3/3\n",
    );
    save(
        "models/one.mtl",
        b"newmtl Bumpy\nmap_Kd ../mixed.png\nmap_Pr ../bumps.png\nPr 0.5\nPm 0.25\nnorm -bm 1 ../bumps.png\n",
    );
    let looks = "const seen = value => typeof value === 'number' ? Math.round(100 * value) : value && Array.from(value.data);
export default class {
    static test = 'in objects:@scene/model.objects; out text:string';
    execute({ objects }) { return { text: JSON.stringify(objects.map(({ geometry, material: { image, roughness, metal, normalMap } }) =>
        [!!image, seen(roughness), seen(metal), seen(normalMap) ?? null, !!geometry.uv])) }; }
}";
    let mut engine = Engine::new().unwrap();
    engine
        .register("model", library_node("model"))
        .await
        .unwrap();
    engine.fixture("looks", looks).unwrap();
    let mut read = |name: &str| -> Value {
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "model":{"kind":"model","values":{"file":folder.path().join(name)}},
            "looks":{"kind":"looks","inputs":{"objects":"model.objects"}}
        }}))
        .unwrap();
        let results = engine.compile(&graph).unwrap().run().unwrap();
        serde_json::from_str(results["looks"]["text"].as_str().unwrap()).unwrap()
    };
    let leaning = json!([128, 128, 255, 255, 209, 128, 226, 255]);
    assert_eq!(
        read("one.gltf"),
        json!([
            [false, [50, 100], 0, leaning, true],
            [true, 59, 0, null, true],
            [false, [50, 100], 0, leaning, true],
        ])
    );
    let plain = json!([128, 128, 255, 255, 168, 128, 225, 255]);
    assert_eq!(
        read("models/one.obj"),
        json!([[true, plain, 25, plain, true]])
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
    let kind = "animation";
    engine.fixture(kind, library_node(kind)).unwrap();
    let things = format!(
        "import {{ readModel }} from '{ROOT}/libraries/scene/model-file.ts';
export default class {{
    file = '';
    static test = 'fields file:string; in file; out objects:@scene/model.objects';
    async execute({{ file }}) {{ return {{ objects: (await readModel(file, signal())).objects }}; }}
}}"
    );
    engine.fixture("things", things).unwrap();
    let time = "export default class { static test = 'out time:number'; execute() { return { time: 1.5 }; } }";
    engine.fixture("time", time).unwrap();
    engine.fixture("parts", PARTS).unwrap();
    let mut parts = |looped: bool| -> Value {
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "things":{"kind":"things","values":{"file":path}},
            "time":{"kind":"time"},
            "animation":{
                "kind":"animation",
                "inputs":{"objects":"things.objects","time":"time.time"},
                "values":{"loop":looped}
            },
            "parts":{"kind":"parts","inputs":{"objects":"animation.objects"}}
        }}))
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
                IDENTITY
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
                IDENTITY
            ],
        ])
    );
}

#[tokio::test]
async fn a_scan_turns_and_resizes_the_ellipsoids_with_their_centers() {
    let folder = tempfile::tempdir().unwrap();
    let mut ply = b"ply\nformat binary_little_endian 1.0\nelement vertex 2\n".to_vec();
    for field in "x y z f_dc_0 f_dc_1 f_dc_2 f_rest_0 opacity rot_0 rot_1 rot_2 rot_3 scale_0 scale_1 scale_2".split_whitespace() {
        ply.extend(format!("property float {field}\n").as_bytes());
    }
    ply.extend(b"end_header\n");
    let mut packed = Vec::new();
    let radii = [0.25f32, 0.5, 1.];
    for y in [0., 10.] {
        let point = [0f32, y, 0.];
        ply.extend(
            point
                .into_iter()
                .chain([4., 0., 0., 17., 0., 2., 0., 0., 2.])
                .chain(radii.map(f32::ln))
                .flat_map(f32::to_le_bytes),
        );
        packed.extend(point.into_iter().chain(radii).flat_map(f32::to_le_bytes));
        packed.extend([128, 128, 128, 128, 218, 128, 128, 218]);
    }
    let mut engine = Engine::new().unwrap();
    engine
        .register("point-cloud", library_node("point-cloud"))
        .await
        .unwrap();
    for (name, bytes) in [("scan.ply", ply), ("scan.splat", packed)] {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        let graph = crate::common::graph(
            json!({"scan": {"kind": "point-cloud", "values": {"file": path}}}),
        );
        let mut plan = engine.compile(&graph).unwrap();
        let out = plan.run().unwrap();
        let places = &out["scan"]["places"];
        if name == "scan.ply" {
            let bright = places[0]["color"][0].as_f64().unwrap();
            assert!((bright - 1.628379167).abs() < 1e-6);
        }
        for (i, y) in [500, -500].into_iter().enumerate() {
            let point = &places[i];
            let vector = |key: &str| [0, 1, 2].map(|k| point[key][k].as_f64().unwrap() as f32);
            assert_eq!(point["position"], json!([0, y, 0]));
            assert_eq!(vector("splat"), [25., 50., 100.]);
            assert_eq!(vector("rotation"), [0., 0., -90.]);
        }
    }
}

#[tokio::test]
async fn packed_splats_use_the_bounds_of_their_own_chunk() {
    let mut ply = b"ply\nformat binary_little_endian 1.0\nelement chunk 2\n".to_vec();
    for name in "min_x min_y min_z max_x max_y max_z min_scale_x min_scale_y min_scale_z max_scale_x max_scale_y max_scale_z min_r min_g min_b max_r max_g max_b".split_whitespace() {
        ply.extend(format!("property float {name}\n").as_bytes());
    }
    ply.extend(b"element vertex 257\nproperty uint packed_position\nproperty uint packed_rotation\nproperty uint packed_scale\nproperty uint packed_color\nend_header\n");
    for x in [0f32, 5.] {
        let a = 0.25f32.ln();
        ply.extend(
            [
                x,
                0.,
                0.,
                x + 5.,
                0.,
                0.,
                a,
                a,
                a,
                a,
                0.,
                0.,
                0.,
                0.,
                0.,
                2.,
                1.,
                1.,
            ]
            .into_iter()
            .flat_map(f32::to_le_bytes),
        );
    }
    for i in 0..257 {
        let x = if i == 256 { 2047u32 << 21 } else { 0 };
        ply.extend(
            [x, 512 << 20 | 512 << 10 | 512, 1023 << 11, 0xff000080]
                .into_iter()
                .flat_map(u32::to_le_bytes),
        );
    }
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("packed.ply");
    std::fs::write(&path, ply).unwrap();
    let mut engine = Engine::new().unwrap();
    engine
        .register("point-cloud", library_node("point-cloud"))
        .await
        .unwrap();
    let graph =
        crate::common::graph(json!({"scan": {"kind": "point-cloud","values":{"file":path}}}));
    let mut plan = engine.compile(&graph).unwrap();
    let out = plan.run().unwrap();
    let places = &out["scan"]["places"];
    assert_eq!(places[0]["position"][0].as_f64(), Some(-500.));
    let last = &places[256];
    assert_eq!(last["position"][0].as_f64(), Some(500.));
    assert_eq!(last["color"][0].as_f64(), Some(2.));
    assert_eq!(last["splat"][1].as_f64(), Some(100.));
    assert!((last["splat"][0].as_f64().unwrap() - 25.).abs() < 1e-4);
    assert!((last["opacity"].as_f64().unwrap() - 128. / 255.).abs() < 1e-6);
}

#[tokio::test]
async fn a_point_cloud_is_the_same_whatever_the_file_is_written_in() {
    let folder = tempfile::tempdir().unwrap();
    let save = |name: &str, bytes: &[u8]| std::fs::write(folder.path().join(name), bytes).unwrap();
    let corner = [500_000.125, 4_000_000.25, 100.5];
    let points = [[0., 0., 0.], [200., 0., 0.], [0., 100., 0.], [0., 0., 50.]]
        .map(|point: [f64; 3]| [0, 1, 2].map(|k| corner[k] + point[k]));
    let paints: [[u8; 3]; 4] = [[255, 0, 51], [0, 255, 0], [0, 0, 255], [102, 102, 102]];
    let rows = points
        .iter()
        .zip(paints)
        .map(|([x, y, z], [r, g, b])| format!("{x} {y} {z} {r} {g} {b}\n"));
    save("text.xyz", rows.collect::<String>().as_bytes());
    let mut splat = b"ply\nformat binary_little_endian 1.0\nelement vertex 4\n\
        property double x\nproperty double y\nproperty double z\n\
        property float f_dc_0\nproperty float f_dc_1\nproperty float f_dc_2\nproperty float opacity\nend_header\n"
        .to_vec();
    for point in points {
        splat.extend(point.iter().flat_map(|n| n.to_le_bytes()));
        splat.extend([0f32, 1., -9., 0.].iter().flat_map(|n| n.to_le_bytes()));
    }
    save("splat.ply", &splat);
    save("short.ply", &splat[..splat.len() - 1]);
    let mut las = vec![0; 227];
    las[..4].copy_from_slice(b"LASF");
    las[24..26].copy_from_slice(&[1, 2]);
    las[96..100].copy_from_slice(&227u32.to_le_bytes());
    las[104] = 2;
    las[105..107].copy_from_slice(&26u16.to_le_bytes());
    las[107..111].copy_from_slice(&4u32.to_le_bytes());
    for k in 0..3 {
        las[131 + 8 * k..139 + 8 * k].copy_from_slice(&0.125f64.to_le_bytes());
        las[155 + 8 * k..163 + 8 * k].copy_from_slice(&corner[k].to_le_bytes());
    }
    for i in 0..4 {
        for k in 0..3 {
            las.extend((((points[i][k] - corner[k]) * 8.) as i32).to_le_bytes());
        }
        las.extend([0; 8]);
        las.extend(paints[i].iter().flat_map(|n| [*n, *n]));
    }
    save("wide.las", &las);

    let seen = "export default class {
    static test = 'in places:points(position:vector3,color?:vector4,opacity?:number); out text:string';
    execute({ places }) {
        if (!places) return { text: null };
        const row = value => value ? Array.from(value).flat().map(n => Math.round(n * 1000) / 1000 + 0) : null;
        return { text: JSON.stringify([row(places.position), row(places.color), row(places.opacity)]) };
    }
}";
    let mut engine = Engine::new().unwrap();
    let kind = library_node("point-cloud");
    engine.register("point-cloud", kind).await.unwrap();
    engine.fixture("seen", seen).unwrap();
    let mut read = |name: &str| -> Result<Value, String> {
        let graph: Graph = serde_json::from_value(json!({"nodes":{
            "cloud":{"kind":"point-cloud","values":{"file":folder.path().join(name)}},
            "seen":{"kind":"seen","inputs":{"places":"cloud.places"}}
        }}))
        .unwrap();
        let mut plan = engine.compile(&graph).unwrap();
        let results = plan.run().unwrap();
        if let Some((_, warning)) = plan.warned().into_iter().next() {
            return Err(warning);
        }
        Ok(serde_json::from_str(results["seen"]["text"].as_str().unwrap()).unwrap())
    };
    let risen = json!([
        -500, -125, 250, 500, -125, 250, -500, -125, -250, -500, 125, 250
    ]);
    let tints = json!([1, 0, 0.2, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0.4, 0.4, 0.4, 1]);
    for name in ["text.xyz", "wide.las"] {
        assert_eq!(read(name).unwrap(), json!([risen, tints, null]), "{name}");
    }
    let tipped = json!([
        -500, 250, 125, 500, 250, 125, -500, -250, 125, -500, 250, -125
    ]);
    let glow = json!([
        0.5, 0.782, 0, 1, 0.5, 0.782, 0, 1, 0.5, 0.782, 0, 1, 0.5, 0.782, 0, 1
    ]);
    assert_eq!(
        read("splat.ply").unwrap(),
        json!([tipped, glow, [0.5, 0.5, 0.5, 0.5]])
    );
    let error = read("short.ply").unwrap_err();
    assert!(error.contains("after 3 of its 4 points"), "{error}");
}
