use crate::{
    common::{graph, graphics, library_node, needs_graphics, node_file, signature},
    patience::until,
};
use gemma::{Engine, Graph, LiveGraph, MediaBuffer};
use gemma_measure::{
    Vec3, add, cross, length, minus,
    sight::{Picture, Seen, World, compare, display, linear},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
};

const NODE: &str = "node";
const LENSES: [&str; 2] = ["Perspective", "Orthographic"];

async fn probe(kind: &str, fixture: &str) -> Option<Engine> {
    if !graphics() {
        return None;
    }
    let mut engine = Engine::new().unwrap();
    let mut spec = signature(kind).clone();
    let ports = json!(spec.inputs);
    let source = format!(
        "import Subject from {:?};
        import {{ memo }} from '@gemma/core/internal.ts';
        import {{ take }} from '@gemma/graphics/pass.ts';
        import {{ cameras, lights, materials, objects }} from '@gemma/scene';
        {fixture}
        const complete = x => Array.isArray(x) ? x.map(complete)
            : x?.target ? cameras.from(x)
            : x?.intensity !== undefined ? lights.from(x)
            : x?.geometry ? objects.from({{ ...x, ...x.material && {{ material: materials.from(x.material) }} }})
            : x;
        const ports = {ports};
        const prepare = memo(values => {{
            const given = {{ detail: 1, object: [], light: [] }};
            for (const [name, value] of Object.entries(supply(values))) {{
                const key = name.replace(/\\d+$/, '');
                const item = value === null ? null : take(ports[key].kind, complete(value), name);
                if (key === name) given[key] = item;
                else given[key].push(item);
            }}
            return given;
        }});
        export default class {{
            values = {{}};
            subject = new Subject();
            execute({{ values }}) {{ return this.subject.execute(prepare(values)); }}
        }};",
        node_file(kind),
    );
    spec.inputs.clear();
    spec.fields.clear();
    spec.fields.insert(
        "values".into(),
        gemma::signatures::Declaration {
            initialized: true,
            ..Default::default()
        },
    );
    spec.inputs.insert(
        "values".into(),
        gemma::signatures::Declaration {
            field: Some("values".into()),
            ..Default::default()
        },
    );
    engine
        .register_signed_at(kind, &source, None, Some(&spec))
        .unwrap();
    Some(engine)
}

async fn library(kind: &str) -> Option<Engine> {
    probe(kind, "const supply = values => values;").await
}

fn alone(kind: &str, values: Value) -> Graph {
    graph(json!({"node": {"kind": kind, "values": {"values": values}}}))
}

fn render(camera: &Value, objects: &Value, lights: &Value) -> Graph {
    let values = json!({"camera": camera, "object0": objects, "light0": lights});
    alone("render", values)
}

fn vec3(value: &Value) -> Vec3 {
    [0, 1, 2].map(|k| value[k].as_f64().unwrap())
}

fn camera(more: Value) -> Value {
    let mut camera = json!({
        "position": [500, 400, 700], "target": [0, 0, 0], "lens": "Perspective",
        "up": [0, 1, 0], "angle": 40, "height": 600, "frame": [65, 37], "clip": [10, 100_000], "shift": [0, 0],
    });
    let fields = more.as_object().unwrap().clone();
    camera.as_object_mut().unwrap().extend(fields);
    camera
}

fn above(height: f64, frame: [usize; 2]) -> Value {
    camera(json!({
        "position": [0, 0, 500], "lens": "Orthographic", "height": height, "frame": frame,
    }))
}

fn sun(rotation: f64, tilt: f64) -> Vec3 {
    let [rotation, tilt] = [rotation, tilt].map(f64::to_radians);
    [
        rotation.sin() * tilt.cos(),
        tilt.sin(),
        rotation.cos() * tilt.cos(),
    ]
}

fn around(intensity: f64) -> Value {
    json!({"color": [1, 1, 1, 1], "intensity": intensity, "corners": false})
}

fn lit(toward: Vec3, fill: f64) -> Value {
    json!([{"color": [1, 1, 1, 1], "intensity": 1. - fill, "toward": toward}, around(fill)])
}

#[derive(Clone, Default)]
struct Mesh {
    position: Vec<Vec3>,
    normal: Vec<Vec3>,
    face: Vec<usize>,
}

impl Mesh {
    fn put(&mut self, corners: [Vec3; 3], normals: [Vec3; 3], face: usize) {
        self.position.extend(corners);
        self.normal.extend(normals);
        self.face.extend([face; 3]);
    }

    fn cube(size: Vec3) -> Self {
        let mut mesh = Self::default();
        for face in 0..6 {
            let (k, side) = (face / 2, if face % 2 > 0 { 1. } else { -1. });
            let [u, v] = [1, 2].map(|step| (k + step) % 3);
            let corner = |[a, b]: [f64; 2]| {
                let mut at = [0.; 3];
                at[k] = side * size[k] / 2.;
                at[u] = side * a * size[u] / 2.;
                at[v] = b * size[v] / 2.;
                at
            };
            let mut normal = [0.; 3];
            normal[k] = side;
            for half in [
                [[-1., -1.], [1., -1.], [1., 1.]],
                [[-1., -1.], [1., 1.], [-1., 1.]],
            ] {
                mesh.put(half.map(corner), [normal; 3], face);
            }
        }
        mesh
    }

    fn plate(width: f64, height: f64) -> Self {
        let whole = Self::cube([width, height, 0.]);
        let [position, normal] = [&whole.position, &whole.normal].map(|list| list[30..].to_vec());
        Self {
            position,
            normal,
            face: vec![0; 6],
        }
    }

    fn ball(radius: f64, fineness: usize) -> Self {
        let mut mesh = Self::default();
        let n = fineness as f64;
        for octant in 0..8 {
            let sides = [0, 1, 2].map(|k| if octant >> k & 1 > 0 { -1. } else { 1. });
            let turned = sides.iter().product::<f64>() < 0.;
            let point = |[a, b]: [usize; 2]| {
                let [a, b] = [a, b].map(|n| n as f64);
                let at = [a * sides[0], b * sides[1], (n - a - b) * sides[2]];
                add([0.; 3], at, 1. / length(at))
            };
            let mut put = |mut corners: [[usize; 2]; 3]| {
                if turned {
                    corners.swap(1, 2);
                }
                let normals = corners.map(point);
                let corners = normals.map(|way| add([0.; 3], way, radius));
                mesh.put(corners, normals, 0);
            };
            for (a, b) in (0..fineness).flat_map(|a| (0..fineness - a).map(move |b| (a, b))) {
                put([[a, b], [a + 1, b], [a, b + 1]]);
                if a + b + 1 < fineness {
                    put([[a + 1, b], [a + 1, b + 1], [a, b + 1]]);
                }
            }
        }
        mesh
    }

    fn record(&self, color: [f64; 4]) -> Value {
        json!({
            "position": self.position.concat(), "normal": self.normal.concat(), "face": self.face,
            "color": vec![color; self.face.len()].concat(),
        })
    }
}

fn turned(way: Vec3, turn: Vec3) -> Vec3 {
    (0..3).fold(way, |way, k| {
        let ((s, c), a, b) = (turn[k].to_radians().sin_cos(), (k + 1) % 3, (k + 2) % 3);
        let mut to = way;
        to[a] = c * way[a] - s * way[b];
        to[b] = s * way[a] + c * way[b];
        to
    })
}

#[derive(Clone)]
struct Thing {
    mesh: Mesh,
    axes: [Vec3; 4],
    color: Vec3,
}

impl Thing {
    fn new(mesh: Mesh, [origin, turn, scale]: [Vec3; 3], color: Vec3) -> Self {
        let axis = |k: usize| {
            let mut way = [0.; 3];
            way[k] = scale[k];
            turned(way, turn)
        };
        let axes = [axis(0), axis(1), axis(2), origin];
        Self { mesh, axes, color }
    }

    fn record(&self) -> Value {
        let [x, y, z, origin] = self.axes;
        let placement = json!({"x": x, "y": y, "z": z, "origin": origin});
        json!({"geometry": self.mesh.record([self.color[0], self.color[1], self.color[2], 1.]), "placement": placement})
    }
}

const STILL: [Vec3; 3] = [[0.; 3], [0.; 3], [1.; 3]];

fn records(things: &[Thing]) -> Value {
    things.iter().map(Thing::record).collect()
}

fn world(camera: &Value, things: &[Thing], light: Vec3, fill: f64) -> World {
    let number = |key: &str| camera[key].as_f64().unwrap();
    let [eye, target] = ["position", "target"].map(|key| vec3(&camera[key]));
    let unit = |way: Vec3| add([0.; 3], way, 1. / length(way));
    let forward = unit(minus(target, eye));
    let right = unit(cross(forward, [0., 1., 0.]));
    let perspective = camera["lens"] == LENSES[0];
    let mut world = World {
        axes: [eye, right, cross(right, forward), forward],
        frame: [0, 1].map(|k| camera["frame"][k].as_f64().unwrap()),
        perspective,
        half: if perspective {
            (number("angle") / 2.).to_radians().tan()
        } else {
            number("height") / 2.
        },
        clip: [0, 1].map(|k| camera["clip"][k].as_f64().unwrap()),
        shift: [0, 1].map(|k| camera["shift"][k].as_f64().unwrap()),
        triangles: Vec::new(),
        light,
        fill,
    };
    for (i, Thing { mesh, axes, .. }) in things.iter().enumerate() {
        let flat = |list: &[Vec3]| list.concat().iter().map(|&n| n as f32).collect::<Vec<_>>();
        let columns = [flat(&mesh.position), flat(&mesh.normal)];
        let faces: Vec<_> = mesh.face.iter().map(|&face| face as f32).collect();
        world.put(i, [&columns[0], &columns[1], &faces], *axes);
    }
    world
}

fn floats(buffer: MediaBuffer) -> Vec<f32> {
    match buffer {
        MediaBuffer::F32(data) => data,
        other => panic!("{other:?}"),
    }
}

struct Shot {
    image: Vec<u8>,
    light: Vec<f32>,
    depth: Vec<f32>,
    ids: Vec<f32>,
}

impl Shot {
    fn level(&self, pixel: usize) -> f64 {
        f64::from(self.light[4 * pixel])
    }
}

fn shoot(engine: &mut Engine, graph: &Graph) -> Shot {
    let mut plan = engine.compile(graph).unwrap();
    plan.run().unwrap();
    let mut read = |port: &str, kind: &str| {
        let made = plan.read_buffer("node", port, Some(kind));
        made.unwrap_or_else(|error| needs_graphics(error))
    };
    let image = match read("image", "rgba8") {
        MediaBuffer::Bytes(image) => image,
        other => panic!("{other:?}"),
    };
    Shot {
        image,
        light: floats(read("image", "rgba16f")),
        depth: floats(read("depthMap", "r32f")),
        ids: floats(read("objectMap", "r32f")),
    }
}

fn things() -> Vec<Thing> {
    let whole = [1.; 3];
    [
        (
            Mesh::plate(700., 700.),
            [[0., -100., 0.], [-90., 0., 0.], whole],
            [0.6, 0.65, 0.7],
        ),
        (
            Mesh::cube([200., 240., 160.]),
            [[-90., 30., -20.], [20., 35., 10.], whole],
            [0.95, 0.5, 0.25],
        ),
        (
            Mesh::ball(90., 5),
            [[140., -70., 90.], [0., 0., 25.], [1.3, 0.6, 1.]],
            [0.3, 0.6, 1.],
        ),
        (
            Mesh::cube([100.; 3]),
            [[180., 50., -140.], [0., -30., 0.], [-0.8, 1.5, 0.5]],
            [1.2, -0.1, 0.5],
        ),
        (
            Mesh::plate(120., 120.),
            [[-200., 60., 160.], [10., 200., 0.], whole],
            [0.2, 0.8, 0.4],
        ),
    ]
    .map(|(mesh, place, color)| Thing::new(mesh, place, color))
    .to_vec()
}

#[tokio::test]
async fn every_pixel_shows_what_a_ray_through_it_meets_first() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let mut seen = |name: &str, camera: &Value, things: &[Thing], light: Vec3, fill: f64| {
        let graph = render(camera, &records(things), &lit(light, fill));
        let shot = shoot(&mut engine, &graph);
        let [width, height] = [0, 1].map(|k| camera["frame"][k].as_u64().unwrap() as usize);
        assert_eq!([&shot.depth, &shot.ids].map(Vec::len), [width * height; 2]);
        let picture = Picture {
            width,
            height,
            image: shot.image,
            light: shot.light,
            depth: shot.depth,
            ids: shot.ids,
            world: world(camera, things, light, fill),
        };
        let colors: Vec<_> = things.iter().map(|thing| thing.color).collect();
        compare(&picture, &colors, name)
    };
    let views = [
        ("from the corner", json!({}), sun(-20., 50.), 0.15),
        (
            "from below",
            json!({"position":[310, -420, 530]}),
            sun(70., -35.),
            0.1,
        ),
        (
            "through a shifted lens",
            json!({"position":[160, 90, 860],"height":400,"shift":[0.3, -0.25]}),
            sun(-20., 50.),
            0.15,
        ),
        (
            "cut open",
            json!({"position":[140, 160, 410],"clip":[290, 610]}),
            sun(-100., 10.),
            0.,
        ),
        (
            "inside the ball",
            json!({"position":[150, -72, 90],"target":[-90, 30, -20],"clip":[5, 5000],"height":150}),
            sun(65., -21.),
            0.,
        ),
    ];
    let mut met = Seen::default();
    for (name, view, light, fill) in views {
        for lens in LENSES {
            let mut camera = camera(view.clone());
            camera["lens"] = json!(lens);
            let name = format!("{lens} {name}");
            let seen = seen(&name, &camera, &things(), light, fill);
            assert!(seen.whole > 450, "{name}: {seen:?}");
            met.edges += seen.edges;
            met.empty += seen.empty;
            met.backs += seen.backs;
            met.things.extend(seen.things);
        }
    }
    assert_eq!(met.things.len(), 5);
    assert!(
        met.edges > 300 && met.empty > 450 && met.backs > 450,
        "{met:?}"
    );

    let mut seed = 7_u32;
    let mut random = |from: f64, to: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        from + (to - from) * f64::from(seed >> 8) / f64::from(1 << 24)
    };
    let marbles: Vec<_> = (0..24)
        .map(|_| {
            let ball = Mesh::ball(random(15., 45.), 4);
            let at = [150., 100., 150.].map(|n| random(-n, n));
            Thing::new(ball, [at, [0.; 3], [1.; 3]], [0; 3].map(|_| random(0., 1.)))
        })
        .collect();
    let seen = seen(
        "marbles",
        &camera(json!({})),
        &marbles,
        sun(-20., 50.),
        0.15,
    );
    assert!(seen.things.len() == 24 && seen.edges > 30, "{seen:?}");
}

#[tokio::test]
async fn light_from_all_around_fills_an_open_face_and_less_of_it_gets_into_a_corner() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let color = [1., 0.5, 0.];
    let plate = Thing::new(Mesh::plate(900., 900.), STILL, color);
    for level in [4., 0.15] {
        let light = json!([{"color": [1, 1, 1, 1], "intensity": level}]);
        let graph = render(
            &above(400., [4, 4]),
            &records(std::slice::from_ref(&plate)),
            &light,
        );
        let shot = shoot(&mut engine, &graph);
        let expected = color.map(|c| level * linear(c));
        for (shown, n) in shot.light.iter().zip([&expected[..], &[1.]].concat()) {
            assert!(
                (f64::from(*shown) - n).abs() < 2e-3,
                "{:?}",
                &shot.light[..4]
            );
        }
    }

    let walls = [-1., 1.].map(|side| {
        let place = [
            [side * 141.4214, 0., 141.4214],
            [0., -45. * side, 0.],
            [1.; 3],
        ];
        Thing::new(Mesh::plate(400., 400.), place, [0.3; 3])
    });
    let mut row = |corners: bool| {
        let light = json!([{"color": [1, 1, 1, 1], "intensity": 1, "corners": corners}]);
        let graph = render(&above(128., [128, 128]), &records(&walls), &light);
        let shot = shoot(&mut engine, &graph);
        let level = |x: usize| shot.level(128 * 64 + x) / linear(0.3);
        (0..128).map(level).collect::<Vec<_>>()
    };
    assert!(row(false).iter().all(|n| (n - 1.).abs() < 2e-3));
    let dark = row(true);
    for x in 0..64 {
        assert!((dark[x] - dark[127 - x]).abs() < 0.08, "{x}: {dark:?}");
        assert!(x == 0 || dark[x] < dark[x - 1] + 0.02, "{x}: {dark:?}");
        assert!(x > 40 || (dark[x] - 1.).abs() < 2e-3, "{x}: {dark:?}");
    }
    assert!((0.6..0.85).contains(&dark[63]), "{dark:?}");
}

async fn pictured(objects: &str, lights: &str, camera: Value) -> Option<Shot> {
    let fixture = format!(
        "import {{ transforms }} from '@gemma/core';
        const plate = {{ position: [[-1, -1], [1, -1], [1, 1], [-1, -1], [1, 1], [-1, 1]].flatMap(([x, y]) => [50 * x, 50 * y, 0]),
            normal: Array(6).fill([0, 0, 1]).flat(), uv: [0, 0, 1, 0, 1, 1, 0, 0, 1, 1, 0, 1] }};
        const plain = (...color) => ({{ width: 1, height: 1, data: Uint8Array.of(...color, 255) }});
        const looks = {objects}, middle = 50 * (looks.length - 1);
        const object0 = looks.map(([turn, look], i) => ({{ geometry: plate, material: {{ tint: [1, 0.5, 0.25, 1], ...look }},
            placement: transforms.from({{ position: [100 * i - middle, 0, 0], rotation: [0, turn, 0] }}) }}));
        const supply = ({{ camera }}) => ({{ camera, object0, light0: {lights} }});",
    );
    let mut engine = probe("render", &fixture).await?;
    Some(shoot(
        &mut engine,
        &alone("render", json!({ "camera": camera })),
    ))
}

#[tokio::test]
async fn a_picture_all_around_lights_what_is_dull_and_shows_in_a_mirror() {
    let white = "{ tint: [1, 1, 1, 1]";
    let turns = format!(
        "[[-45, {white}, metal: 1, roughness: 0 }}], [0, {white}, roughness: 1 }}], [45, {white}, metal: 1, roughness: 0 }}]]"
    );
    let sky = "[{ color: [1, 1, 1, 1], intensity: 0.5, image: { width: 16, height: 8,
        data: Float16Array.from(Array.from({ length: 128 }, (_, i) => i % 16 < 8 ? [0, 0.5, 0, 1] : [4, 0, 0, 1]).flat()) } }]";
    let Some(shot) = pictured(&turns, sky, above(100., [12, 4])).await else {
        return;
    };
    for (x, expected) in [(1, [0., 0.25, 0.]), (5, [1., 0.125, 0.]), (9, [2., 0., 0.])] {
        let shown = &shot.light[4 * (12 + x)..][..3];
        let mut pairs = shown.iter().zip(expected);
        let close = pairs.all(|(&n, m)| (n - m).abs() < 0.03 * m + 1e-4);
        assert!(close, "{x}: {shown:?}");
    }
}

#[tokio::test]
async fn longitude_wraps_after_a_globe_is_copied_and_reshaped() {
    let fixture = r#"
        import { copied } from 'ROOT/libraries/scene/copies.ts';
        import { moved } from 'ROOT/libraries/scene/moved.ts';
        import { surfaceOf } from 'ROOT/libraries/scene/primitives.ts';
        const supply = ({ camera, repeat }) => {
            const mesh = surfaceOf("Sphere", [400, 400, 400], 16);
            const geometry = moved(copied(mesh, [[0, 0, 0]], "Origin").copies, () => ({}));
            const step = { width: 4, height: 2, data: Float32Array.of(1, 1, 0, 0, 1, 1, 0, 0) };
            const band = { width: 256, height: 128, data: Float32Array.from({ length: 256 * 128 }, (_, i) => +(i % 256 < 8 || i % 256 >= 248)) };
            const shader = { source: "input band: texture;\nfn shade(s: Surface) -> vec3f { return vec3f(s.color.r, look(band, s.uv).r, 0.5 + 0.5 * s.normal.x); }",
                images: [{ picture: band }], numbers: [], lists: [] };
            return { camera, object0: [{ geometry, material: { image: step, heightMap: step, height: 150, shader, repeat: repeat ?? undefined } }] };
        };"#
        .replace("ROOT", env!("GEMMA_TEST_ROOT"));
    let Some(mut engine) = probe("render", &fixture).await else {
        return;
    };
    let camera = camera(
        json!({"position":[-500,-400,-700], "lens":"Orthographic", "height":440, "frame":[258,258]}),
    );
    let mut draw = |repeat: Value| {
        let graph = alone("render", json!({"camera":camera, "repeat":repeat}));
        shoot(&mut engine, &graph).light
    };
    let once = draw(Value::Null);
    let twice = draw(json!([1, 2]));
    for x in [128, 129] {
        let at = 4 * (129 * 258 + x);
        assert!((once[at] - 0.5).abs() < 0.01);
        assert!(once[at + 1] > 0.99);
        assert!((once[at + 2] - twice[at + 2]).abs() < 0.002);
    }
}

#[tokio::test]
async fn pictures_of_a_material_act_like_the_numbers_and_slopes_they_show() {
    let tilt = (64_f64 / 127.).asin();
    let ramp = |rise: f64| {
        let height = -rise * tilt.tan();
        format!(
            "heightMap: {{ width: 32, height: 1, data: Float32Array.from({{ length: 32 }}, (_, i) => i / 32) }}, height: {height}"
        )
    };
    let looks = [
        (0., "roughness: 128 / 255".into()),
        (0., "roughness: plain(128, 128, 128)".into()),
        (
            0.,
            "roughness: 128 / 255, normalMap: plain(128, 128, 255)".into(),
        ),
        (tilt.to_degrees(), String::new()),
        (0., "normalMap: plain(192, 128, 238)".into()),
        (0., ramp(100.)),
        (0., ramp(50.) + ", repeat: [2, 1]"),
        (0., ramp(50.) + ", repeat: 2"),
        (0., "metal: 1".into()),
        (0., "metal: plain(255, 255, 255)".into()),
    ];
    let looks = looks.map(|(turn, look)| format!("[{turn}, {{ {look} }}]"));
    let sun = "[{ color: [1, 1, 1, 1], intensity: 1, toward: [0.36, 0.48, 0.8] }]";
    let wide = 32 * looks.len();
    let camera = above(100., [wide, 32]);
    let Some(shot) = pictured(&format!("[{}]", looks.join(", ")), sun, camera).await else {
        return;
    };
    let shown = |i: usize| &shot.light[4 * (wide * 16 + 32 * i + 12)..][..3];
    for (known, like) in [(0, 1), (0, 2), (3, 4), (3, 5), (3, 6), (3, 7), (8, 9)] {
        let (known, like) = (shown(known), shown(like));
        let mut pairs = known.iter().zip(like);
        let close = pairs.all(|(a, b)| (a - b).abs() < 0.01 * a);
        assert!(close, "{known:?} {like:?}");
    }
    assert!(shown(3)[0] > 1.05 * shown(0)[0], "{:?}", shown(3));
}

#[tokio::test]
async fn a_shadow_has_a_smooth_edge_as_wide_as_its_distance() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let camera = camera(json!({
        "position": [0, 900, 0], "target": [0, 0, -1], "lens": "Orthographic", "height": 20, "frame": [512, 16],
    }));
    let mut light = lit(sun(90., 45.), 0.);
    light[0]["size"] = json!(6);
    light[0]["shadows"] = json!(true);
    let mut edge = |height: f64| {
        let flat = |size: f64, at: Vec3| {
            let place = [at, [-90., 0., 0.], [1.; 3]];
            Thing::new(Mesh::plate(size, size), place, [1.; 3])
        };
        let things = [flat(4000., [0.; 3]), flat(300., [height, height, 0.])];
        let shot = shoot(&mut engine, &render(&camera, &records(&things), &light));
        let row: Vec<_> = (0..240)
            .map(|x| shot.level(512 * 8 + x) / shot.level(512 * 8))
            .collect();
        let levels = [0, 1, 2].map(|part| {
            row.iter()
                .filter(|&&level| (level > 0.1) as usize + (level > 0.9) as usize == part)
                .count()
        });
        assert!(levels[0] > 50, "{levels:?}");
        let [even, odd] = [0, 1].map(|from| {
            let (pairs, _) = row[from..].as_chunks();
            pairs.iter().map(|[a, b]| a - b).sum::<f64>()
        });
        assert!((0.7..1.4).contains(&(even / odd)), "{even} and {odd}");
        levels[1]
    };
    let [near, far] = [150., 450.].map(&mut edge);
    assert!(
        near > 15 && (2.5..3.5).contains(&(far as f64 / near as f64)),
        "{near} and {far}"
    );
}

#[tokio::test]
async fn a_slanted_edge_has_no_steps_however_bright_it_is() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    for fill in [1., 8.] {
        for turn in [2., 92.] {
            let upright = turn > 90.;
            let at = if upright {
                [-150., 0., 0.]
            } else {
                [0., -150., 0.]
            };
            let place = [at, [0., 0., turn], [1.; 3]];
            let plate = Thing::new(Mesh::plate(300., 300.), place, [1.; 3]);
            let graph = render(
                &above(96., [96, 96]),
                &records(&[plate]),
                &json!([around(fill)]),
            );
            let shot = shoot(&mut engine, &graph);
            let shown = |x: usize, y: usize| {
                let at = if upright { 96 * x + y } else { 96 * y + x };
                display(shot.level(at).min(1.))
            };
            for (x, y) in (4..91).flat_map(|x| (4..92).map(move |y| (x, y))) {
                let step = (shown(x, y) - shown(x + 1, y)).abs();
                assert!(step < 64., "{fill} {turn} at {x}, {y}: {step}");
            }
        }
    }
}

#[tokio::test]
async fn a_scene_looks_the_same_whatever_was_drawn_before() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let objects = records(&things());
    let seen = |x: f64, detail: f64, dark: usize| {
        let camera = camera(json!({"position":[310. + x, 260., 530.],"frame":[96, 54]}));
        let lamp = |place: Value, intensity: f64| {
            let mut lamp = json!({
                "color": [1, 1, 1, 1], "intensity": intensity, "toward": sun(-20., 50.), "size": 3, "shadows": true, "detail": detail,
            });
            if !place.is_null() {
                lamp["position"] = place;
            }
            lamp
        };
        let place = json!([120, 300, 200]);
        let mut lights = vec![
            lamp(Value::Null, 0.85),
            around(0.15),
            lamp(place.clone(), 1.),
        ];
        lights.extend(vec![lamp(place, 0.); dark]);
        render(&camera, &objects, &json!(lights))
    };
    let steps = [(0., 1.), (1., 1.), (40., 1.), (40., 0.6)].map(|(x, n)| seen(x, n, 0));
    let fresh = steps
        .each_ref()
        .map(|step| shoot(&mut engine, step).light.clone());
    let [one, four] = [0, 3].map(|dark| shoot(&mut engine, &seen(0., 0.5, dark)));
    assert!(same_colors(&one, &four));

    let mut live = engine.live(&steps[0]).unwrap();
    for (i, (step, fresh)) in steps.iter().zip(fresh).enumerate() {
        live.update(step).unwrap();
        live.refresh(&[NODE.into()]).unwrap();
        let light = live.read_buffer(NODE, "image", Some("rgba16f")).unwrap();
        let far = floats(light)
            .iter()
            .zip(&fresh)
            .filter(|(a, b)| (*a - *b).abs() > 0.02)
            .count();
        assert!(far < 8, "{i}");
    }
}

fn same_colors(a: &Shot, b: &Shot) -> bool {
    let mut pairs = a.image.iter().zip(&b.image);
    pairs.all(|(a, b)| a.abs_diff(*b) <= 1)
}

#[tokio::test]
async fn splats_follow_the_camera_and_show_through_one_another() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let red = json!({"length": 2, "position": [0, 0, 4, 36, 0, 4], "splat": [10, 2, 1, 5, 5, 5],
        "rotation": [0, 0, 45, 0, 0, 0], "opacity": [0.6, 0.6], "color": [1, 0, 0, 1, 1, 0, 0, 1]});
    let blue = json!({"length": 1, "position": [0, 0, -4], "splat": [1, 5, 7],
        "rotation": [0, 90, 0], "opacity": [0.7], "color": [0, 0, 1, 1]});
    for sign in [1., -1.] {
        let view = camera(
            json!({"position": [0, 0, sign * 100.], "lens": "Orthographic", "height": 65, "frame": [65, 65]}),
        );
        let graph = alone(
            "render",
            json!({"camera": view, "object0": red, "object1": blue}),
        );
        let shot = shoot(&mut engine, &graph);
        for (i, pixel) in shot.light.as_chunks::<4>().0.iter().enumerate() {
            let x = (i % 65) as f64 * sign - 32. * sign;
            let y = 32. - (i / 65) as f64;
            let alpha = |a: f64, r: f64| {
                let value = a * (-0.5 * r).exp();
                if value < 1. / 255. { 0. } else { value }
            };
            let r = alpha(0.6, (x + y).powi(2) / 200.6 + (x - y).powi(2) / 8.6);
            let edge = alpha(0.6, ((x - 36.).powi(2) + y * y) / 25.3);
            let r = r + edge * (1. - r);
            let b = alpha(0.7, x * x / 49.3 + y * y / 25.3);
            let (r, b) = if sign > 0. {
                (r, b * (1. - r))
            } else {
                (r * (1. - b), b)
            };
            for (&got, want) in pixel.iter().zip([r, 0., b, r + b]) {
                assert!(
                    (f64::from(got) - want).abs() < 0.005,
                    "{x} {y} {sign}: {pixel:?} vs {r} {b}"
                );
            }
        }
    }
    let wall = Mesh::plate(25., 25.).record([0., 0., 0., 1.]);
    let view = camera(json!({"position": [0, 0, 100], "frame": [65, 65]}));
    let graph = alone(
        "render",
        json!({"camera": view, "object0": red, "object1": blue, "object2": [wall], "light0": [{"intensity": 0}]}),
    );
    let shot = shoot(&mut engine, &graph);
    let middle = 32 * 65 + 32;
    let pixel = &shot.light[4 * middle..4 * middle + 4];
    assert!(
        (pixel[0] - 0.6).abs() < 0.002 && pixel[2] < 0.002 && pixel[3] == 1.,
        "{pixel:?}"
    );
    assert_eq!(shot.ids[middle], 3.);
    for (z, want) in [(-4., 0.6), (10., 0.3)] {
        let mut placement = STILL;
        placement[0][2] = z;
        let mut plate = Thing::new(Mesh::plate(25., 25.), placement, [0.; 3]).record();
        plate["material"] = json!({"tint": [0, 0, 0, 0.5]});
        let graph = alone(
            "render",
            json!({"camera": view, "object0": red, "object1": [plate], "light0": [{"intensity": 0}]}),
        );
        let shot = shoot(&mut engine, &graph);
        assert!((shot.light[4 * middle] - want).abs() < 0.005);
        assert!((shot.light[4 * middle + 3] - 0.8).abs() < 0.005);
    }
    let view = above(65., [65, 65]);
    let mixed = json!([{"position": [-12, 0, 0], "splat": [5, 5, 5], "scale": [0, 1, 1]}, {"position": [12, 0, 0]}]);
    let graph = alone("render", json!({"camera": view, "object0": mixed}));
    let shot = shoot(&mut engine, &graph);
    for i in [middle - 12, middle + 12] {
        assert!(shot.light[4 * i + 3] > 0.98);
    }
    let long = json!({"length": 1, "position": [0, 0, 0], "splat": [1e12, 2, 2]});
    let graph = alone("render", json!({"camera": view, "object0": long}));
    let shot = shoot(&mut engine, &graph);
    assert!(shot.light[4 * (middle + 31) + 3] > 0.98);
    assert!(shot.light[4 * (middle + 65 * 10) + 3] < 0.01);
}

#[tokio::test]
async fn dots_and_lines_are_round_and_fade_when_they_are_smaller_than_a_pixel() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let camera = camera(json!({
        "position": [0, 0, 1000], "lens": "Orthographic", "height": 400, "frame": [96, 96],
    }));
    let mut cover = |shape: Value, depth: Option<f32>| {
        let shot = shoot(
            &mut engine,
            &render(&camera, &shape, &lit([0., 0., 1.], 0.15)),
        );
        if let Some(depth) = depth {
            let middle = 48 * 96 + 48;
            let [far, id] = [&shot.depth, &shot.ids].map(|map| map[middle]);
            assert!((far - depth).abs() < 1. && id == 1., "{far} {id}");
        }
        f64::from(shot.light.iter().skip(3).step_by(4).sum::<f32>())
    };
    let near = |found: f64, wanted: f64, share: f64| {
        assert!((found / wanted - 1.).abs() < share, "{found} {wanted}");
    };
    let dots = |places: &[Vec3], size: f64| {
        let position = places.concat();
        json!({"length": places.len(), "position": position, "scale": vec![size; places.len()]})
    };
    near(cover(dots(&[[0.; 3]], 20.), Some(950.)), PI * 144., 0.01);
    let many: Vec<_> = (0..200)
        .map(f64::from)
        .map(|i| [(i % 20.) * 18.3 - 180., (i / 20.).floor() * 31.7 - 150., 0.])
        .collect();
    near(cover(dots(&many, 0.2), None), 50. * PI * 0.24 * 0.24, 0.03);

    let lines = |places: &[Vec3], links: &[[f64; 2]], width: f64, opacity: f64| {
        let [from, to] = [0, 1].map(|end| links.iter().map(|link| link[end]).collect::<Vec<_>>());
        json!([{
            "points": {"length": places.len(), "position": places.concat()}, "width": width,
            "links": {"length": links.len(), "from": from, "to": to, "opacity": vec![opacity; links.len()]},
        }])
    };
    let places = [[-100., 0., 0.], [0.; 3], [0., 100., 0.]];
    let links = [[1., 1.], [0., 1.], [1., 2.], [-1., 0.], [2., 3.], [0.5, 2.]];
    let bent = 2. * (24. * 12. + PI * 36.) - (36. + 0.75 * PI * 36.);
    for opacity in [1., 0.5, 0.] {
        let depth = (opacity == 1.).then_some(975.);
        let found = cover(lines(&places, &links, 50., opacity), depth);
        assert!((found - bent * opacity).abs() < 6., "{found} {opacity}");
    }
    let ends: Vec<_> = many
        .iter()
        .flat_map(|&at| [at, add(at, [5., 24., 0.], 1.)])
        .collect();
    let links: Vec<_> = (0..200)
        .map(f64::from)
        .map(|i| [2. * i, 2. * i + 1.])
        .collect();
    let long = 5f64.hypot(24.) * 0.24;
    near(
        cover(lines(&ends, &links, 0.4, 1.), None),
        200. * (long * 0.096 + PI * 0.048 * 0.048),
        0.03,
    );
}

#[tokio::test]
async fn copies_show_like_the_same_things_one_by_one_and_faint_ones_let_through() {
    let fixture = format!(
        "import {{ transforms }} from '@gemma/core';
        import {{ copied }} from '{root}/libraries/scene/copies.ts';
        import {{ surfaceOf }} from '{root}/libraries/scene/primitives.ts';
        function supply({{ camera, light0, values: {{ shape = 'Box', places, alone }} }}) {{
            const mesh = surfaceOf(shape, [100, shape === 'Plane' ? 160 : 100, shape === 'Plane' ? 0 : 100], shape === 'Sphere' ? 4 : 1);
            const object0 = alone ? places.map(place => ({{ geometry: mesh, placement: transforms.from(place), material: {{ tint: place.color }} }}))
                : [{{ geometry: copied(mesh, places, 'Origin').copies }}];
            return {{ camera, light0, object0 }};
        }}",
        root = env!("GEMMA_TEST_ROOT"),
    );
    let Some(mut engine) = probe("render", &fixture).await else {
        return;
    };
    let mut shown = |camera: &Value, lights: Value, settings: Value| {
        let values = json!({"camera": camera, "light0": lights, "values": settings});
        shoot(&mut engine, &alone("render", values))
    };
    let places: Value = [
        ([-200., -100., 50.], 25., 0.),
        ([-60., 50., -100.], -50., 0.25),
        ([120., -60., 0.], 140., 0.6),
        ([220., -100., 100.], 10., 0.9),
        ([200., 40., 300.], 0., 1.),
    ]
    .iter()
    .map(|&(at, degrees, amount): &(Vec3, f64, f64)| {
        let part = |n: f64| 1. + (n - 1.) * amount;
        let scale = [-0.5, 1.6, 1.2].map(part);
        let color = [1., 0.6, 0.2, 1.].map(part);
        json!({"position": at, "rotation": [0., degrees, 0.], "scale": scale, "color": color})
    })
    .collect();
    let camera = camera(json!({"angle":32,"frame":[192, 108]}));
    for shape in ["Box", "Sphere", "Plane"] {
        let [single, together] = [true, false].map(|alone| {
            let settings = json!({"shape": shape, "places": places, "alone": alone});
            shown(&camera, lit(sun(30., 50.), 0.15), settings)
        });
        let seen: BTreeSet<_> = single.ids.iter().map(|&id| id as usize).collect();
        assert_eq!(seen.len(), 6, "{shape}: {seen:?}");
        let shown = single.image.iter().zip(&together.image);
        let other = shown.filter(|(a, b)| a.abs_diff(**b) > 1).count();
        assert!(500 * other < single.image.len(), "{shape}: {other}");
        let pairs = single.depth.iter().zip(&together.depth);
        let apart = pairs.filter(|(a, b)| (*a - *b).abs() > 2e-5 * **a).count();
        assert!(500 * apart < single.depth.len(), "{shape}: {apart}");
    }

    let mut center = |count: usize, opacity: f64| {
        let place = |z: usize| json!({"position":[0, 0, z],"color":[1, 1, 1, 1],"opacity":opacity});
        let places: Vec<_> = (0..count).map(place).collect();
        let shot = shown(
            &above(100., [9, 9]),
            json!([around(1.)]),
            json!({"places": places}),
        );
        shot.image[4 * 40..4 * 41].to_vec()
    };
    assert_eq!(center(1, 1.), [255; 4]);
    assert_eq!(center(1, 0.4), [255, 255, 255, 102]);
    assert_eq!(center(1, 0.), [0; 4]);
    assert!(center(100, 0.05)[3] > 250);
}

#[tokio::test]
async fn a_pick_meets_the_first_thing_on_its_ray() {
    let Some(engine) = library("pick-object").await else {
        return;
    };
    let (camera, things) = (
        camera(json!({"frame":[97, 55],"shift":[0.1, -0.05]})),
        things(),
    );
    let world = world(&camera, &things, [0.; 3], 0.);
    let [ground, front] = [&things[..1], &things[1..]].map(records);
    let aimed = |[x, y]: [f64; 2]| {
        let values =
            json!({"camera": camera, "object0": ground, "object1": front, "position": [x, y]});
        alone("pick-object", values)
    };
    let mut live = engine.live(&aimed([0.; 2])).unwrap();
    let mut pick = |spot: [f64; 2]| {
        live.update(&aimed(spot)).unwrap();
        live.step().unwrap();
        until(|| {
            live.step().unwrap();
            live.refresh(&[NODE.into()]).unwrap();
            let found = crate::common::row(&live.results()[NODE]);
            found["over"].is_boolean().then_some(found).ok_or(spot)
        })
    };
    let mut met = BTreeSet::new();
    for i in 0..60 {
        let [x, y] = [f64::from(i * 37 % 97) - 47.7, f64::from(i * 23 % 55) - 26.7];
        let (found, hit) = (pick([x, y]), world.look([x + 48.5, 27.5 - y]));
        assert_eq!(found["over"], hit.is_some(), "{x} {y}");
        met.insert(hit.map(|hit| hit.thing));
        let Some(hit) = hit else { continue };
        let row = usize::from(hit.thing > 0);
        assert_eq!(found["objectNumber"], json!(row), "{x} {y}");
        assert_eq!(found["item"], json!(hit.thing - row), "{x} {y}");
        let (from, way) = world.ray([x + 48.5, 27.5 - y]);
        let away = length(minus(vec3(&found["position"]), add(from, way, hit.depth)));
        assert!(away < 0.05, "{x} {y} {away}");
    }
    assert!(met.len() > 4 && met.contains(&None), "{met:?}");
}

#[tokio::test]
async fn a_mesh_brings_a_color_for_each_corner_and_zero_alpha_hides_the_face() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let squares = [
        ([[0.2, 0.4, 0.6, 1.]; 3], [51, 102, 153]),
        (
            [[1., 0., 0., 1.], [0., 1., 0., 1.], [0., 0., 1., 1.]],
            [179, 89, 179],
        ),
        ([[2., -1., 0.4, 1.]; 3], [255, 0, 102]),
        ([[1., 1., 1., 0.]; 3], [0, 0, 255]),
    ];
    let mut look = |tint: Vec3| -> Vec<([u8; 3], f32)> {
        let mut mesh = Mesh::default();
        let mut colors = Vec::new();
        let wall = [[0., 0., 1., 1.]; 3];
        for (i, (corners, _)) in squares.iter().enumerate() {
            for (z, corners) in [(100., corners), (0., &wall)] {
                let at = |[u, v]: [f64; 2]| [100. * (i as f64 + u), 100. * v, z];
                for (half, order) in [
                    ([[0., 0.], [1., 0.], [1., 1.]], [0, 1, 2]),
                    ([[0., 0.], [1., 1.], [0., 1.]], [0, 1, 2]),
                ] {
                    mesh.put(half.map(at), [[0., 0., 1.]; 3], 0);
                    colors.extend(order.iter().flat_map(|&k| corners[k]));
                }
            }
        }
        let mut geometry = mesh.record([1.; 4]);
        geometry["color"] = json!(colors);
        let material = json!({"tint": [tint[0], tint[1], tint[2], 1.]});
        let camera = camera(json!({
            "position": [200, 50, 500], "target": [200, 50, 0], "lens": "Orthographic", "height": 100, "frame": [40, 10],
        }));
        let objects = json!([{"geometry": geometry, "material": material}]);
        let shot = shoot(
            &mut engine,
            &render(&camera, &objects, &json!([around(1.)])),
        );
        let middles = (0..4).map(|i| 5 * 40 + 10 * i + 5);
        middles
            .map(|at| {
                let [r, g, b, alpha] = shot.image[4 * at..4 * at + 4].try_into().unwrap();
                assert_eq!(alpha, 255);
                ([r, g, b], shot.depth[at])
            })
            .collect()
    };
    let expected = squares.map(|square| square.1);
    let shown = look([1.; 3]);
    let depths = [400., 400., 400., 500.];
    assert!(shown.iter().copied().eq(expected.into_iter().zip(depths)));
    let less = look([0.5, 1., 1.])[1].0;
    let near = |(a, b): (&u8, u8)| a.abs_diff(b) <= 1;
    assert!(less.iter().zip([87, 89, 179]).all(near), "{less:?}");
}

#[tokio::test]
async fn changing_surface_literals_keeps_the_other_inputs_in_place() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let cube = Mesh::cube([100.; 3]).record([1.; 4]);
    for red in [0.25, 0.75] {
        let source = format!(
            "input count: i32;
             input blue: f32;
             fn shade(s: Surface) -> vec3f {{
               let red = {red:.7};
               let green = -0.5;
               return vec3f(red, green + f32(count), blue);
             }}"
        );
        let shader = json!({"source": source, "numbers": [1, 0, 0, 0, 0.125, 0, 0, 0], "images": [], "lists": []});
        let object = json!({"geometry": cube, "material": {"shader": shader}});
        let graph = render(&above(80., [4, 4]), &object, &around(0.));
        let shot = shoot(&mut engine, &graph);
        assert_eq!(&shot.light[..4], &[red, 0.5, 0.125, 1.]);
    }
}

#[tokio::test]
async fn render_uses_default_lighting_and_names_the_faulty_object() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let cube = Mesh::cube([100.; 3]).record([1.; 4]);
    let whole = json!({
        "camera": {"position": [500, 400, 700], "target": [0, 0, 0], "frame": [64, 36]},
        "object0": {"geometry": cube}, "light0": lit(sun(-20., 50.), 0.15),
    });
    for port in ["camera", "object0", "light0"] {
        let mut values = whole.clone();
        values.as_object_mut().unwrap().remove(port);
        let made = engine
            .compile(&alone("render", values))
            .unwrap()
            .run()
            .unwrap();
        for name in ["image", "depthMap", "objectMap", "scene"] {
            assert_eq!(made[NODE].contains_key(name), port != "object0", "{port}");
        }
    }
    let shader = "fn shade(s: Surface) -> vec3f { return vec3f(s.uv, 0.0); }";
    let shader = json!({"source": shader, "numbers": [], "images": [], "lists": []});
    let painted = json!([{"geometry": cube}, {"geometry": cube, "material": {"tint": [1, 1, 1, 1], "shader": shader}}]);
    let mut values = whole;
    values["object1"] = painted;
    let mut live = engine.live(&alone("render", values)).unwrap();
    live.refresh(&[NODE.into()]).unwrap();
    let found = &live.errors()[NODE];
    assert!(found.contains("Item 1 of Object 2 needs UVs"), "{found}");
}

#[tokio::test]
async fn extreme_inputs_give_an_empty_picture_or_a_right_one() {
    let Some(mut engine) = library("render").await else {
        return;
    };
    let mut covered = |name: &str, view: Value, mesh: Mesh, place: [Vec3; 3]| {
        let mut camera = camera(view);
        camera["frame"] = json!([64, 36]);
        let thing = Thing::new(mesh, place, [1., 0.5, 0.2]);
        let graph = render(&camera, &records(&[thing]), &lit(sun(-20., 50.), 0.15));
        let shot = shoot(&mut engine, &graph);
        let far = camera["clip"][1].as_f64().unwrap();
        let (pixels, _) = shot.image.as_chunks::<4>();
        for (pixel, &depth) in pixels.iter().zip(&shot.depth) {
            assert!(depth.is_finite(), "{name}: {depth}");
            assert!(pixel[3] > 0 || f64::from(depth) >= far.min(3e38), "{name}");
        }
        pixels.iter().filter(|pixel| pixel[3] > 0).count()
    };
    let cube = || Mesh::cube([200.; 3]);
    let at = |place: Vec3| [place, [0.; 3], [1.; 3]];
    let scaled = |n: f64| [[0.; 3], [0.; 3], [n; 3]];
    let whole = covered("plain", json!({}), cube(), STILL);
    assert!(whole > 100);
    for (name, view, place) in [
        ("behind the camera", json!({}), at([1000., 800., 1400.])),
        ("beyond the far plane", json!({"clip":[10, 500]}), STILL),
        ("no size", json!({}), scaled(0.)),
        ("too small", json!({}), scaled(1e-12)),
        ("far away", json!({}), at([1e300, 0., 0.])),
        ("too large", json!({}), scaled(1e200)),
        ("walls beyond the far plane", json!({}), scaled(1e12)),
    ] {
        assert_eq!(covered(name, view, cube(), place), 0, "{name}");
    }
    for (name, view, place) in [
        ("inside out", json!({}), scaled(-1.)),
        ("no limit", json!({"clip":[1e-300, 1e39]}), STILL),
        (
            "a long way off",
            json!({"position":[1e9 + 500., 400, 700],"target":[1e9, 0, 0]}),
            at([1e9, 0., 0.]),
        ),
    ] {
        assert_eq!(covered(name, view, cube(), place), whole, "{name}");
    }
    let flat = [[0.; 3], [0.; 3], [1., 0., 1.]];
    for (name, mesh, place) in [
        ("a flat transform", cube(), flat),
        ("a flat mesh", Mesh::cube([0., 200., 200.]), STILL),
    ] {
        let count = covered(name, json!({}), mesh, place);
        assert!(count > 30 && count < whole, "{name}: {count}");
    }
    let sheet = Mesh::plate(5000., 4000.);
    let edge = covered("edge", json!({"position":[900, 0, 0]}), sheet, STILL);
    assert_eq!(edge, 0);
    let view = json!({"position":[0, 0, 100],"target":[30, 10, 0]});
    let inside = covered("eye on a face", view, cube(), STILL);
    assert_eq!(inside, 64 * 36);
}

fn places(live: &LiveGraph) -> BTreeMap<u64, f64> {
    let places = json!(live.results()[NODE]["places"]);
    let found: Vec<_> = places
        .as_array()
        .unwrap()
        .iter()
        .map(|place| {
            let x = place["position"][0].as_f64().unwrap();
            (place["id"].as_u64().unwrap(), x)
        })
        .collect();
    assert!(found.is_sorted_by(|a, b| a.0 < b.0));
    found.into_iter().collect()
}

#[tokio::test]
async fn a_particle_keeps_its_speed_and_its_id_while_others_die() {
    if !graphics() {
        return;
    }
    let mut engine = Engine::new().unwrap();
    engine
        .register("particles", library_node("particles"))
        .await
        .unwrap();
    let settings =
        json!({"rate": 300, "life": 0.5, "velocity": [1, 0, 0], "spread": 0, "variation": 0.5});
    let node = json!({"node": {"kind": "particles", "values": settings}});
    let mut live = engine.live(&graph(node)).unwrap();
    let ticks: Vec<_> = (0..60)
        .map(|_| {
            live.step().unwrap();
            live.refresh(&[NODE.into()]).unwrap();
            assert!(live.errors().is_empty(), "{:?}", live.errors());
            places(&live)
        })
        .collect();
    let mut early = 0;
    for three in ticks.windows(3) {
        for (id, x) in &three[1] {
            match (three[0].get(id), three[2].get(id)) {
                (Some(before), Some(after)) => {
                    assert!(x > before && (after - 2. * x + before).abs() < 1e-5, "{id}");
                }
                (_, None) if three[2].keys().next() < Some(id) => early += 1,
                _ => {}
            }
        }
    }
    assert!(early > 20, "{early}");
}
