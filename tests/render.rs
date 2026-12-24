mod common;
use common::library_node;
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    time::Duration,
};

type Vec3 = [f64; 3];

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const NODES: [&str; 15] = [
    "camera",
    "lens",
    "project",
    "render",
    "light",
    "mesh",
    "object",
    "material",
    "instance",
    "transform-3d",
    "apply-transform",
    "vector",
    "composite",
    "mask",
    "fixed",
];
const VECTORS: &str = "export default {
    config: { value: [] }, validate: { value: Array.isArray },
    outputs: { value: array(vector(3)), first: vector(3) },
    execute: ({ config: { value } }) => ({ value, first: value[0] ?? null }),
}";
const EMPTY: &str = "
    import { Surface } from 'ROOT/libraries/scene/surface.js';
    import { cameraShape } from 'ROOT/libraries/scene/view.js';
    import { lightShape } from 'ROOT/libraries/scene/material.js';
    export default {
        outputs: { camera: cameraShape, mesh: Surface, light: lightShape, meshes: array(Surface) },
        execute: () => ({ camera: null, mesh: null, light: null, meshes: [] }),
    };";
const STAGE: &str = "
    import { transform } from '@gemma/core';
    import { Surface } from 'ROOT/libraries/scene/surface.js';
    import { objectShape } from 'ROOT/libraries/scene/material.js';
    const painted = (mesh, color) => {
        const columns = Object.keys(mesh.mesh).map(key => [key, readBuffer(mesh, key)]);
        return createMesh({ ...mesh.mesh, color: vector(3) }, { ...Object.fromEntries(columns),
            color: Array.from({ length: 3 * mesh.vertices }, (_, i) => color[i % 3]) });
    };
    export default {
        config: { colors: [] }, validate: { colors: Array.isArray },
        inputs: { meshes: array(Surface), places: array(transform(3)) },
        outputs: { objects: array(objectShape) },
        execute({ inputs: { meshes, places }, config: { colors } }) {
            if (!meshes || !places) return null;
            const all = meshes.map((mesh, i) => painted(mesh, colors[i]));
            return { objects: places.map((placement, i) => ({ geometry: all[i % all.length], placement })) };
        },
    };";
const SUN: &str = "
    import { lightShape } from 'ROOT/libraries/scene/material.js';
    import { lightFrom } from 'ROOT/libraries/scene/raster.js';
    export default {
        config: { around: -20, above: 50, fill: 0.15 }, outputs: { lights: array(lightShape) },
        execute: ({ config: { around, above, fill } }) => ({ lights: [
            { mode: 'Directional', toward: lightFrom(around, above), color: [1, 1, 1], intensity: 1 - fill },
            { mode: 'Ambient', toward: [0, 0, 0], color: [1, 1, 1], intensity: fill },
        ] }),
    };";
const CROWD: &str = "
    import { transform, transforms } from '@gemma/core';
    export default {
        config: { count: 0 }, outputs: { places: array(transform(3)) },
        execute: ({ config: { count } }) => ({ places: Array.from({ length: count }, (_, i) =>
            transforms.from({ position: [0.618, 0.755, 0.57].map(n => (i * n % 1 - 0.5) * 6) })) }),
    };";
const SPOTS: &str = "
    import { Surface, surfacePoints } from 'ROOT/libraries/scene/surface.js';
    export default {
        inputs: { mesh: Surface }, config: { spots: [] }, validate: { spots: Array.isArray },
        outputs: { points: array(vector(3)) },
        execute({ inputs, config }) {
            const find = surfacePoints(inputs.mesh);
            return { points: config.spots.map(spot => find(...spot).position) };
        },
    };";

const STANDS: &str = "export default {
    config: { stands: [] }, validate: { stands: Array.isArray },
    outputs: { elements: array(struct({ position: vector(3), rotation: vector(3) })), amounts: array(number()) },
    execute: ({ config: { stands } }) => ({
        elements: stands.map(([position, turn]) => ({ position, rotation: [0, turn, 0] })),
        amounts: stands.map(stand => stand[2]),
    }),
}";
const SQUARES: &str = "export default {
    config: { squares: [], wall: [] }, validate: { squares: Array.isArray, wall: Array.isArray },
    outputs: ({ config: { wall } }) => ({
        mesh: mesh({ position: vector(3), normal: vector(3), color: wall.length > 1 ? vector(wall.length) : number() }),
    }),
    execute({ config: { squares, wall } }) {
        const position = [], normal = [], color = [], size = wall.length;
        const square = (x, z, colors) => [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]].forEach(([u, v], i) => {
            position.push(x + u, v, z);
            normal.push(0, 0, 1);
            color.push(...colors[i % 3].slice(0, size));
        });
        squares.forEach((colors, i) => {
            square(i, 1, colors);
            square(i, 0, [wall, wall, wall]);
        });
        const attributes = { position: vector(3), normal: vector(3), color: size > 1 ? vector(size) : number() };
        return { mesh: createMesh(attributes, { position, normal, color }) };
    },
}";

async fn prepare(mut engine: Engine) -> Engine {
    for kind in NODES {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let own = [
        ("vectors", VECTORS),
        ("empty", EMPTY),
        ("stage", STAGE),
        ("sun", SUN),
        ("crowd", CROWD),
        ("spots", SPOTS),
        ("stands", STANDS),
        ("squares", SQUARES),
    ];
    for (kind, source) in own {
        let source = source.replace("ROOT", ROOT);
        engine.register(kind, source).await.unwrap();
    }
    engine
}

async fn library() -> Engine {
    prepare(Engine::new().unwrap()).await
}

async fn library_on(backend: &str) -> Option<Engine> {
    let choose = format!("process.env.GEMMA_RENDER = {backend:?};");
    let mut engine = Engine::new().unwrap();
    let source = format!("{choose} export default {{ outputs: {{}}, execute: () => ({{}}) }};");
    engine.register("backend", source).await.unwrap();
    let mut engine = prepare(engine).await;
    let scene = Scene::new(json!({"frame":[8, 8]}), json!({}), &things());
    let mut plan = engine.compile(&scene.graph()).unwrap();
    let results = plan.run().unwrap();
    let linear = !results["render"]["frame"].is_null();
    assert_eq!(linear, backend == "gpu");
    let image = plan.read_buffer("render", "image", None);
    drop(plan);
    match image {
        Ok(_) => Some(engine),
        Err(error) => {
            let error = error.to_string();
            assert!(error.contains("There is no WebGPU adapter"), "{error}");
            let note = "NOT CHECKED on a GPU: there is no WebGPU adapter\n";
            std::io::Write::write_all(&mut std::io::stderr(), note.as_bytes()).unwrap();
            None
        }
    }
}

macro_rules! on_each_backend {
    ($($check:ident)*) => {$(
        mod $check {
            #[tokio::test]
            async fn by_default() {
                super::$check(super::library().await).await;
            }
            #[tokio::test]
            async fn on_the_cpu() {
                super::$check(super::library_on("cpu").await.unwrap()).await;
            }
            #[tokio::test]
            async fn on_the_gpu() {
                if let Some(engine) = super::library_on("gpu").await {
                    super::$check(engine).await;
                }
            }
        }
    )*};
}
on_each_backend! {
    every_pixel_shows_what_a_ray_through_it_meets_first
    a_pin_on_a_face_keeps_its_pixel_and_hides_behind_surfaces
    copies_show_like_the_same_things_set_up_one_by_one
    a_mesh_brings_a_color_for_each_triangle_and_no_alpha_takes_it_away
    every_size_fits_the_frame_of_its_camera
}

async fn editor() -> Engine {
    let prelude = include_str!("../src/prelude.js");
    prepare(Engine::for_editor(prelude, Duration::from_secs(5)).unwrap()).await
}

fn add(a: Vec3, b: Vec3, times: f64) -> Vec3 {
    [0, 1, 2].map(|k| a[k] + times * b[k])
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
fn vec3(value: &Value) -> Vec3 {
    [0, 1, 2].map(|k| value[k].as_f64().unwrap())
}

const LENSES: [&str; 2] = ["Perspective", "Orthographic"];

#[derive(Clone)]
struct Thing {
    mesh: Value,
    place: Value,
    color: Vec3,
}

fn thing(mesh: Value, place: Value, color: Vec3) -> Thing {
    Thing { mesh, place, color }
}

#[derive(Clone, Default)]
struct Scene {
    nodes: Vec<Value>,
    cables: Vec<Value>,
    things: Vec<Thing>,
    light: Value,
}

impl Scene {
    fn new(camera: Value, light: Value, things: &[Thing]) -> Self {
        Self::sized("Full", camera, light, things)
    }

    fn sized(size: &str, camera: Value, light: Value, things: &[Thing]) -> Self {
        let colors: Vec<_> = things.iter().map(|thing| thing.color).collect();
        let mut scene = Self::default()
            .node("render", "render", json!({"size":size}))
            .seen_from(camera)
            .node("meshes", "vector", json!({}))
            .node("places", "vector", json!({}))
            .node("stage", "stage", json!({"colors": colors}))
            .cable("meshes:value", "stage:meshes")
            .cable("places:value", "stage:places")
            .cable("stage:objects", "render:mesh");
        for (i, thing) in things.iter().enumerate() {
            let [mesh, place] = ["mesh", "place"].map(|name| format!("{name}{i}"));
            scene = scene
                .node(&mesh, "mesh", thing.mesh.clone())
                .node(&place, "transform-3d", thing.place.clone())
                .cable(&format!("{mesh}:mesh"), &format!("meshes:in{i}"))
                .cable(&format!("{place}:transform"), &format!("places:in{i}"));
        }
        scene.things = things.to_vec();
        if light == json!({}) {
            scene
        } else {
            scene.lit(light)
        }
    }

    fn seen_from(self, mut camera: Value) -> Self {
        let camera_keys = camera.as_object_mut().unwrap();
        let lens = ["projection", "angle", "height", "frame", "clip"];
        let lens = lens
            .iter()
            .filter_map(|key| camera_keys.remove_entry(*key))
            .collect();
        self.node("lens", "lens", lens)
            .node("camera", "camera", camera)
            .cable("lens:lens", "camera:lens")
            .cable("camera:camera", "render:camera")
    }

    fn lit(mut self, light: Value) -> Self {
        self.light = light.clone();
        self.node("sun", "sun", light)
            .cable("sun:lights", "render:lights")
    }

    fn node(mut self, id: &str, kind: &str, config: Value) -> Self {
        let node = json!({"id": id, "kind": kind, "config": config});
        self.nodes.push(node);
        self
    }

    fn cable(mut self, from: &str, to: &str) -> Self {
        let end = |text: &str| {
            let (node, port) = text.split_once(':').unwrap();
            json!({"node": node, "port": port})
        };
        let cable = json!({"from": end(from), "to": end(to)});
        self = self.without(to);
        self.cables.push(cable);
        self
    }

    fn without(mut self, port: &str) -> Self {
        let (node, port) = port.split_once(':').unwrap();
        self.cables
            .retain(|cable| cable["to"] != json!({"node": node, "port": port}));
        self
    }

    fn graph(&self) -> Graph {
        serde_json::from_value(json!({"nodes": self.nodes, "connections": self.cables})).unwrap()
    }
}

struct Triangle {
    corners: [Vec3; 3],
    normals: [Vec3; 3],
    outward: Vec3,
    thing: usize,
    face: usize,
}

#[derive(Clone, Copy)]
struct Hit {
    depth: f64,
    level: f64,
    thing: usize,
    face: usize,
    back: bool,
}

struct World {
    camera: Value,
    axes: [Vec3; 4],
    triangles: Vec<Triangle>,
    light: Vec3,
    fill: f64,
}

impl World {
    fn ray(&self, [x, y]: [f64; 2]) -> (Vec3, Vec3) {
        let [eye, right, up, forward] = self.axes;
        let number = |key: &str| self.camera[key].as_f64().unwrap();
        let [w, h] = [0, 1].map(|k| self.camera["frame"][k].as_f64().unwrap());
        let perspective = self.camera["lens"] == "Perspective";
        let half = if perspective {
            (number("angle") / 2.).to_radians().tan()
        } else {
            number("height") / 2.
        };
        let across = add([0.; 3], right, (2. * x / w - 1.) * half * w / h);
        let side = add(across, up, (1. - 2. * y / h) * half);
        if perspective {
            (eye, add(forward, side, 1.))
        } else {
            (add(eye, side, 1.), forward)
        }
    }

    fn look(&self, place: [f64; 2]) -> Option<Hit> {
        let (from, way) = self.ray(place);
        let [near, far] = ["near", "far"].map(|key| self.camera[key].as_f64().unwrap());
        let mut first: Option<Hit> = None;
        for triangle in &self.triangles {
            let [a, b, c] = triangle.corners;
            let facing = dot(way, triangle.outward);
            let depth = dot(add(a, from, -1.), triangle.outward) / facing;
            if !(near..=far).contains(&depth) || first.is_some_and(|hit| hit.depth <= depth) {
                continue;
            }
            let at = add(from, way, depth);
            let shares = [[b, c], [c, a], [a, b]]
                .map(|side| dot(turn(at, side), triangle.outward))
                .map(|area| area / dot(triangle.outward, triangle.outward));
            if shares.iter().any(|&share| share < 0.) {
                continue;
            }
            let normal = (0..3).fold([0.; 3], |sum, k| add(sum, triangle.normals[k], shares[k]));
            let side = if facing > 0. { -1. } else { 1. };
            let facing = side * dot(normal, self.light) / length(normal);
            first = Some(Hit {
                depth,
                level: self.fill + (1. - self.fill) * facing.max(0.),
                thing: triangle.thing,
                face: triangle.face,
                back: side < 0.,
            });
        }
        first
    }
}

fn linear(n: f64) -> f64 {
    let n = n.clamp(0., 1.);
    if n <= 0.04045 {
        n / 12.92
    } else {
        ((n + 0.055) / 1.055).powf(2.4)
    }
}

fn display(n: f64) -> f64 {
    if n <= 0.0031308 {
        255. * n * 12.92
    } else {
        255. * (1.055 * n.powf(1. / 2.4) - 0.055)
    }
}

fn turn(at: Vec3, [b, c]: [Vec3; 2]) -> Vec3 {
    cross(add(b, at, -1.), add(c, at, -1.))
}

struct Shot {
    width: usize,
    height: usize,
    image: Vec<u8>,
    depth: Vec<f32>,
    results: BTreeMap<String, Values>,
    world: World,
}

fn bytes(buffer: MediaBuffer) -> Vec<u8> {
    match buffer {
        MediaBuffer::Bytes(data) => data,
        other => panic!("{other:?}"),
    }
}

fn floats(buffer: MediaBuffer) -> Vec<f32> {
    match buffer {
        MediaBuffer::F32(data) => data,
        other => panic!("{other:?}"),
    }
}

fn shoot(engine: &mut Engine, scene: &Scene) -> Shot {
    let mut plan = engine.compile(&scene.graph()).unwrap();
    let results = plan.run().unwrap();
    let mut triangles = Vec::new();
    for thing in 0..scene.things.len() {
        let mesh = format!("mesh{thing}");
        let mut column = |key| floats(plan.read_buffer(&mesh, "mesh", Some(key)).unwrap());
        let (position, normal, face) = (column("position"), column("normal"), column("face"));
        let place = &results[&format!("place{thing}")]["transform"];
        let [x, y, z, origin] = ["x", "y", "z", "origin"].map(|key| vec3(&place[key]));
        let volume = dot(x, cross(y, z));
        let dual = [cross(y, z), cross(z, x), cross(x, y)];
        let read = |data: &[f32], i: usize| [0, 1, 2].map(|k| f64::from(data[3 * i + k]));
        let carry = |axes: [Vec3; 3], start: Vec3, p: Vec3| {
            (0..3).fold(start, |sum, k| add(sum, axes[k], p[k]))
        };
        for (i, face) in face.iter().enumerate().step_by(3) {
            let order = if volume < 0. { [0, 2, 1] } else { [0, 1, 2] };
            let corners = order.map(|k| carry([x, y, z], origin, read(&position, i + k)));
            let normals = order.map(|k| {
                let normal = carry(dual, [0.; 3], read(&normal, i + k));
                add([0.; 3], normal, volume.signum() / length(normal))
            });
            triangles.push(Triangle {
                corners,
                normals,
                outward: turn(corners[0], [corners[1], corners[2]]),
                thing,
                face: *face as usize,
            });
        }
    }
    let number = |key: &str, default: f64| scene.light[key].as_f64().unwrap_or(default);
    let [around, above] = [("around", -20.), ("above", 50.)].map(|(k, n)| number(k, n) * PI / 180.);
    let camera = results["camera"]["camera"].clone();
    let world = World {
        axes: ["eye", "right", "up", "forward"].map(|key| vec3(&camera[key])),
        camera,
        triangles,
        light: [
            around.sin() * above.cos(),
            above.sin(),
            around.cos() * above.cos(),
        ],
        fill: number("fill", 0.15),
    };
    let image = &results["render"]["image"]["texture"];
    let [width, height] = ["width", "height"].map(|key| image[key].as_u64().unwrap() as usize);
    let shot = Shot {
        width,
        height,
        image: bytes(plan.read_buffer("render", "image", None).unwrap()),
        depth: floats(plan.read_buffer("render", "depth", None).unwrap()),
        results,
        world,
    };
    assert_eq!(shot.image.len(), 4 * width * height);
    assert_eq!(shot.depth.len(), width * height);
    shot
}

const PLACES: [f64; 9] = [3., 6., 0., 7., 4., 1., 8., 2., 5.];

impl Shot {
    fn nine(&self, i: usize) -> [Option<Hit>; 9] {
        let [x, y] = [i % self.width, i / self.width].map(|n| n as f64);
        std::array::from_fn(|k| {
            let place = [x + (PLACES[k] + 0.5) / 9., y + (k as f64 + 0.5) / 9.];
            self.world.look(self.place(place))
        })
    }

    fn pixel(&self, i: usize) -> [u8; 4] {
        self.image[4 * i..4 * i + 4].try_into().unwrap()
    }

    fn place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let frame = &self.world.camera["frame"];
        [x / self.width as f64, y / self.height as f64]
            .iter()
            .zip([0, 1])
            .map(|(share, k)| share * frame[k].as_f64().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap()
    }
}

#[derive(Debug, Default)]
struct Seen {
    whole: usize,
    edges: usize,
    empty: usize,
    backs: usize,
    things: BTreeSet<usize>,
}

fn compare(shot: &Shot, colors: &[Vec3], name: &str) -> Seen {
    let far = shot.world.camera["far"].as_f64().unwrap();
    let mut seen = Seen::default();
    for i in 0..shot.width * shot.height {
        let hits = shot.nine(i);
        let at = format!("{name} at {}, {}", i % shot.width, i / shot.width);
        let depth = f64::from(shot.depth[i]);
        match hits[4] {
            Some(hit) => assert!(
                (depth - hit.depth).abs() < 1e-6 * hit.depth,
                "{at}: {depth}, not {}",
                hit.depth
            ),
            None => assert_eq!(shot.depth[i], far as f32, "{at}"),
        }
        let met: Vec<_> = hits.iter().flatten().collect();
        let pixel = shot.pixel(i);
        let alpha = (255. * met.len() as f64 / 9.).round();
        assert_eq!(f64::from(pixel[3]), alpha, "{at}: {pixel:?}");
        if met.is_empty() {
            assert_eq!(pixel, [0; 4], "{at}");
            seen.empty += 1;
            continue;
        }
        seen.things.extend(met.iter().map(|hit| hit.thing));
        seen.backs += usize::from(met.iter().all(|hit| hit.back));
        if met.len() == 9 {
            seen.whole += 1;
        } else {
            seen.edges += 1;
        }
        for channel in 0..3 {
            let levels = met
                .iter()
                .map(|hit| hit.level * linear(colors[hit.thing][channel]));
            let mean = levels.clone().sum::<f64>() / met.len() as f64;
            let spread = levels.clone().fold(0., f64::max) - levels.fold(f64::INFINITY, f64::min);
            let ends = [-1., 1.].map(|way| mean + way * 0.25 * spread).map(display);
            let level = f64::from(pixel[channel]);
            assert!(
                (ends[0] - 0.55..=ends[1] + 0.55).contains(&level),
                "{at}: {pixel:?}, not {mean} with a spread of {spread}"
            );
        }
    }
    seen
}

fn things() -> Vec<Thing> {
    vec![
        thing(
            json!({"shape":"Plane","width":7,"height":7,"divisions":1}),
            json!({"position":[0,-1,0],"rotation":[-90,0,0]}),
            [0.6, 0.65, 0.7],
        ),
        thing(
            json!({"width":2,"height":2.4,"depth":1.6,"divisions":1}),
            json!({"position":[-0.9,0.3,-0.2],"rotation":[20,35,10]}),
            [0.95, 0.5, 0.25],
        ),
        thing(
            json!({"shape":"Sphere","width":1.8,"height":1.8,"depth":1.8,"divisions":4}),
            json!({"position":[1.4,-0.7,0.9],"rotation":[0,0,25],"scale":[1.3,0.6,1]}),
            [0.3, 0.6, 1.],
        ),
        thing(
            json!({"divisions":1}),
            json!({"position":[1.8,0.5,-1.4],"rotation":[0,-30,0],"scale":[-0.8,1.5,0.5],"pivot":[0.3,0.2,0]}),
            [1.2, -0.1, 0.5],
        ),
        thing(
            json!({"shape":"Plane","width":1.2,"height":1.2,"divisions":1}),
            json!({"position":[-2,0.6,1.6],"rotation":[10,200,0]}),
            [0.2, 0.8, 0.4],
        ),
    ]
}

async fn every_pixel_shows_what_a_ray_through_it_meets_first(mut engine: Engine) {
    let views = [
        ("from the corner", json!({}), json!({})),
        (
            "from below",
            json!({"eye":[3.1,-4.2,5.3]}),
            json!({"around":70,"above":-35,"fill":0.1}),
        ),
        (
            "cut open",
            json!({"eye":[1.4,1.6,4.1],"clip":[2.9,6.1]}),
            json!({"around":-100,"above":10,"fill":0}),
        ),
        (
            "inside the ball",
            json!({"eye":[1.5,-0.72,0.9],"target":[-0.9,0.3,-0.2],"clip":[0.05,50],"height":1.5}),
            json!({"around":200,"above":100,"fill":0}),
        ),
    ];
    let things = things();
    let colors: Vec<_> = things.iter().map(|thing| thing.color).collect();
    let mut met = Seen::default();
    for (name, camera, light) in views {
        for lens in LENSES {
            let mut camera = camera.clone();
            camera["projection"] = json!(lens);
            camera["frame"] = json!([97, 55]);
            let shot = shoot(&mut engine, &Scene::new(camera, light.clone(), &things));
            let seen = compare(&shot, &colors, &format!("{lens} {name}"));
            assert!(seen.whole > 1000, "{lens} {name}: {seen:?}");
            met.edges += seen.edges;
            met.empty += seen.empty;
            met.backs += seen.backs;
            met.things.extend(seen.things);
        }
    }
    assert_eq!(met.things.len(), 5);
    assert!(
        met.edges > 1000 && met.empty > 1000 && met.backs > 1000,
        "{met:?}"
    );

    let mut seed = 7_u32;
    let mut random = |from: f64, to: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        from + (to - from) * f64::from(seed >> 8) / f64::from(1 << 24)
    };
    let marbles: Vec<_> = (0..24)
        .map(|_| {
            let size = random(0.3, 0.9);
            thing(
                json!({"shape":"Sphere","width":size,"height":size,"depth":size,"divisions":2}),
                json!({"position":[random(-1.5, 1.5), random(-1., 1.), random(-1.5, 1.5)]}),
                [0; 3].map(|_| random(0., 1.)),
            )
        })
        .collect();
    let colors: Vec<_> = marbles.iter().map(|marble| marble.color).collect();
    let scene = Scene::new(json!({"frame":[97, 55]}), json!({}), &marbles);
    let seen = compare(&shoot(&mut engine, &scene), &colors, "marbles");
    assert!(seen.things.len() == 24 && seen.edges > 100, "{seen:?}");
}

async fn a_pin_on_a_face_keeps_its_pixel_and_hides_behind_surfaces(mut engine: Engine) {
    let spots = json!([
        [0, 0.8, 0.7],
        [1, 0.3, 0.6],
        [2, 0.5, 0.5],
        [3, 0.7, 0.2],
        [4, 0.25, 0.8],
        [5, 0.5, 0.4]
    ]);
    let (mut open, mut own, mut other, mut unclear) = (0, 0, 0, 0);
    for lens in LENSES {
        for turn in (7..360).step_by(15) {
            let things = [
                thing(
                    json!({"width":2,"height":2.4,"depth":1.6,"divisions":1}),
                    json!({"rotation":[12, turn, 5],"scale":[1, 0.8, 1.3]}),
                    [0.95, 0.5, 0.25],
                ),
                thing(
                    json!({"shape":"Sphere","width":1.6,"height":1.6,"depth":1.6}),
                    json!({"position":[2.1, 1.2, 1.6]}),
                    [0.3, 0.6, 1.],
                ),
            ];
            let camera = json!({"projection":lens,"frame":[384, 216]});
            let scene = Scene::new(camera, json!({}), &things)
                .node("spots", "spots", json!({"spots":spots}))
                .node("pins", "apply-transform", json!({}))
                .node("project", "project", json!({}))
                .cable("mesh0:mesh", "spots:mesh")
                .cable("spots:points", "pins:points")
                .cable("place0:transform", "pins:transform")
                .cable("pins:value", "project:points")
                .cable("camera:camera", "project:camera")
                .cable("render:depth", "project:depthMap");
            let shot = shoot(&mut engine, &scene);
            let project = &shot.results["project"];
            for face in 0..6 {
                let position = [0, 1].map(|k| project["position"][face][k].as_f64().unwrap());
                let depth = project["depth"][face].as_f64().unwrap();
                let at = format!("{lens}, {turn} degrees, face {face} at {position:?}");
                let first = shot.world.look(position).unwrap();
                let [x, y] = position.map(|n| (n - 0.5).floor());
                let corners = [[0., 0.], [1., 0.], [0., 1.], [1., 1.]]
                    .map(|[i, j]| [x + i, y + j])
                    .map(|[x, y]| (x, y, shot.world.look([x + 0.5, y + 0.5])));
                let same = |hit: Hit| (hit.thing, hit.face) == (first.thing, first.face);
                if !corners.iter().all(|corner| corner.2.is_some_and(same)) {
                    unclear += 1;
                    continue;
                }
                let visible = (first.depth - depth).abs() < 1e-6 * depth;
                assert_eq!(project["visible"][face], visible, "{at}");
                if !visible {
                    assert!(first.depth < depth, "{at}");
                    *[&mut own, &mut other][first.thing] += 1;
                    continue;
                }
                open += 1;
                assert_eq!((first.thing, first.face), (0, face), "{at}");
                let even = |depth: f64| if lens == LENSES[0] { 1. / depth } else { depth };
                let found: f64 = corners
                    .iter()
                    .map(|&(i, j, _)| {
                        let share = [(position[0], i), (position[1], j)]
                            .map(|(n, corner)| 1. - (n - 0.5 - corner).abs());
                        let pixel = j as usize * shot.width + i as usize;
                        share[0] * share[1] * even(f64::from(shot.depth[pixel]))
                    })
                    .sum();
                assert!((even(found) - depth).abs() < 2e-6 * depth, "{at}: {depth}");
                let [x, y] = position.map(|n| n as usize);
                let pixel = shot.pixel(y * shot.width + x);
                for (level, share) in pixel.iter().zip(things[0].color) {
                    let expected = display(linear(share) * first.level);
                    assert!(
                        (f64::from(*level) - expected).abs() <= 1.,
                        "{at}: {pixel:?}"
                    );
                }
            }
        }
    }
    let counts = [open, own, other, unclear];
    assert!(counts[..3].iter().all(|&count| count > 70), "{counts:?}");
    assert!(unclear < 30, "{counts:?}");
}

fn turned([x, y, z]: Vec3, degrees: f64) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [c * x + s * z, y, c * z - s * x]
}

fn same_shape(a: &Shot, b: &Shot) -> bool {
    let alpha = |shot: &Shot| {
        shot.image
            .iter()
            .skip(3)
            .step_by(4)
            .copied()
            .collect::<Vec<_>>()
    };
    let near = |(a, b): (&f32, &f32)| (a - b).abs() <= 1e-6 * a;
    alpha(a) == alpha(b) && a.depth.iter().zip(&b.depth).all(near)
}

fn same_colors(a: &Shot, b: &Shot) -> bool {
    a.image
        .iter()
        .zip(&b.image)
        .all(|(a, b)| a.abs_diff(*b) <= 1)
}

#[tokio::test]
async fn the_light_stays_in_the_world_while_the_camera_and_the_things_move() {
    let mut engine = library().await;
    let mut shoot = |around: f64, table: f64, light: f64| {
        let camera = json!({"eye":turned([5., 4., 7.], around),"frame":[97, 55]});
        let mut scene = Scene::new(camera, json!({"around":light}), &things()).node(
            "table",
            "transform-3d",
            json!({"rotation":[0, table, 0]}),
        );
        for i in 0..5 {
            scene = scene.cable("table:transform", &format!("place{i}:parent"));
        }
        shoot(&mut engine, &scene)
    };
    let before = shoot(0., 0., -20.);
    let walk = shoot(40., 0., -20.);
    assert!(!same_shape(&before, &walk));
    let faces = |shot: &Shot| {
        let mut faces = BTreeMap::new();
        for i in 0..shot.width * shot.height {
            let kinds = shot
                .nine(i)
                .map(|hit| hit.map(|hit| (hit.thing, hit.face, hit.back)));
            if let Some(kind) = kinds[0].filter(|kind| kind.0 != 2 && kinds == [Some(*kind); 9]) {
                let found = faces.entry(kind).or_insert(shot.pixel(i));
                assert_eq!(*found, shot.pixel(i), "{kind:?}");
            }
        }
        faces
    };
    let (one, two) = (faces(&before), faces(&walk));
    let both: Vec<_> = one.keys().filter(|kind| two.contains_key(kind)).collect();
    assert!(both.len() >= 6, "{both:?}");
    for kind in both {
        assert_eq!(one[kind], two[kind], "{kind:?}");
    }
    let turn = shoot(0., -40., -60.);
    assert!(same_shape(&walk, &turn) && same_colors(&walk, &turn));
    let shade = shoot(0., -40., -20.);
    assert!(same_shape(&walk, &shade) && !same_colors(&walk, &shade));
}

#[tokio::test]
async fn a_list_draws_the_same_in_any_order_and_an_empty_one_draws_nothing() {
    let mut engine = library().await;
    let place = |x: f64, y: f64| json!({"position":[x, y, 0],"rotation":[0, 40. * x, 0]});
    let row = [
        ([-1.6, 0.], [0.9, 0.2, 0.1]),
        ([0., 0.4], [0.1, 0.3, 0.9]),
        ([1.6, -0.4], [0.2, 0.8, 0.4]),
    ];
    let mut row = row.map(|([x, y], color)| thing(json!({"divisions":1}), place(x, y), color));
    let scene = |row: &[Thing]| Scene::new(json!({"frame":[160, 90]}), json!({}), row);
    let whole = shoot(&mut engine, &scene(&row));
    let none = scene(&row)
        .node("none", "empty", json!({}))
        .cable("none:meshes", "render:mesh");
    let none = shoot(&mut engine, &none);
    assert!(none.image.iter().all(|&level| level == 0));
    assert!(none.depth.iter().all(|&depth| depth == 1000.));
    row.reverse();
    let reversed = shoot(&mut engine, &scene(&row));
    assert!(same_shape(&whole, &reversed) && same_colors(&whole, &reversed));
}

async fn copies_show_like_the_same_things_set_up_one_by_one(mut engine: Engine) {
    let gold = [1., 0.6, 0.2];
    let pose = [-0.5, 1.6, 1.2];
    let copies = [
        ([-2., -1., 0.5], 25., 0.),
        ([-0.6, 0.5, -1.], -50., 0.25),
        ([1.2, -0.6, 0.], 140., 0.6),
        ([2.2, -1., 1.], 10., 0.9),
        ([2., 0.4, 3.], 0., 1.),
    ];
    for mesh in [
        json!({"divisions":1}),
        json!({"shape":"Sphere","divisions":4}),
        json!({"shape":"Plane","height":1.6,"divisions":1}),
    ] {
        {
            let things = copies.iter().map(|&(at, degrees, amount)| {
                let way = turned([0.3 * amount, 0.8 * amount, 0.], degrees);
                let part = |n: f64| 1. + (n - 1.) * amount;
                let place = json!({
                    "position":add(at, way, 1.),"rotation":[0, degrees, 0],"scale":pose.map(part),
                });
                thing(mesh.clone(), place, gold.map(part))
            });
            let things: Vec<_> = things.collect();
            let camera = json!({"angle":32,"frame":[192, 108]});
            let single = Scene::new(camera, json!({"around":30}), &things);
            let config = json!({"move":[0.3, 0.8, 0],"scale":pose});
            let together = single
                .clone()
                .node("original", "mesh", mesh.clone())
                .node("stands", "stands", json!({"stands":copies}))
                .node("gold", "vectors", json!({"value":[gold]}))
                .node("copies", "instance", config)
                .cable("original:mesh", "copies:original")
                .cable("stands:elements", "copies:elements")
                .cable("stands:amounts", "copies:amount")
                .cable("gold:first", "copies:color")
                .cable("copies:copies", "render:mesh");
            let [single, together] = [single, together].map(|scene| shoot(&mut engine, &scene));
            let rays = (0..192 * 108).step_by(7).map(|i| [i % 192, i / 192]);
            let hits = rays.filter_map(|at| single.world.look(single.place(at.map(f64::from))));
            let seen: BTreeSet<_> = hits.map(|hit| hit.thing).collect();
            assert_eq!(seen.len(), 5, "{mesh}: {seen:?}");
            assert!(same_shape(&single, &together), "{mesh}");
            assert!(same_colors(&single, &together), "{mesh}");
        }
    }
}

async fn a_mesh_brings_a_color_for_each_triangle_and_no_alpha_takes_it_away(mut engine: Engine) {
    let wall = [0., 0., 1., 1.];
    let squares = [
        ([[0.2, 0.4, 0.6, 1.]; 3], [51, 102, 153]),
        (
            [[1., 0., 0., 1.], [0., 1., 0., 1.], [0., 0., 1., 1.]],
            [85, 85, 85],
        ),
        ([[2., -1., 0.4, 1.]; 3], [255, 0, 102]),
        ([[1., 1., 1., 1.]; 3], [255; 3]),
        ([[1., 1., 1., 0.]; 3], [0, 0, 255]),
    ];
    let mut look = |size: usize, tint: Option<Vec3>| -> Vec<([u8; 3], f32)> {
        let corners = squares.map(|square| square.0);
        let camera = json!({"projection":"Orthographic","height":1,"eye":[2.5, 0.5, 5],"target":[2.5, 0.5, 0],"frame":[50, 10]});
        let mut scene = Scene::default()
            .node("render", "render", json!({}))
            .seen_from(camera)
            .lit(json!({"fill":1}))
            .node(
                "squares",
                "squares",
                json!({"squares":corners,"wall":wall[..size]}),
            )
            .cable("squares:mesh", "render:mesh");
        if let Some(tint) = tint {
            scene = scene
                .node("tint", "vectors", json!({"value":[tint]}))
                .node("material", "material", json!({}))
                .node("object", "object", json!({}))
                .cable("tint:first", "material:tint")
                .cable("material:material", "object:material")
                .cable("squares:mesh", "object:mesh")
                .cable("object:object", "render:mesh");
        }
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        let image = bytes(plan.read_buffer("render", "image", None).unwrap());
        let depth = floats(plan.read_buffer("render", "depth", None).unwrap());
        let middles = (0..5).map(|i| 5 * 50 + 10 * i + 5);
        middles
            .map(|at| {
                let [r, g, b, alpha] = image[4 * at..4 * at + 4].try_into().unwrap();
                assert_eq!(alpha, 255);
                ([r, g, b], depth[at])
            })
            .collect()
    };
    let expected = squares.map(|square| square.1);
    let at = [4., 4., 4., 4., 5.];
    assert!(look(4, None).into_iter().eq(expected.into_iter().zip(at)));
    let less: Vec<_> = look(4, Some([0.6, 1., 1.])).iter().map(|n| n.0).collect();
    assert_eq!(less[1], [47, 85, 85]);
    assert_eq!([less[2], less[4]], [expected[2], expected[4]]);
    let plain = look(3, None);
    assert_eq!(plain[..4], look(4, None)[..4]);
    assert_eq!(plain[4], ([255; 3], 4.));
    assert!(look(1, None).iter().all(|&n| n == ([214, 214, 209], 4.)));
}

#[tokio::test]
async fn a_faint_copy_lets_through_what_is_behind_it() {
    let Some(mut engine) = library_on("gpu").await else {
        return;
    };
    let camera = json!({"projection":"Orthographic","height":1,"eye":[0, 0, 5],"target":[0, 0, 0],"frame":[9, 9]});
    let mut center = |opacity: f64| {
        let scene = Scene::default()
            .node("render", "render", json!({}))
            .seen_from(camera.clone())
            .lit(json!({"fill":1}))
            .node("mesh", "mesh", json!({"divisions":1}))
            .node("white", "vectors", json!({"value":[[1, 1, 1]]}))
            .node("stands", "stands", json!({"stands":[[[0, 0, 0], 0, 1]]}))
            .node("copy", "instance", json!({"opacity":opacity}))
            .cable("mesh:mesh", "copy:original")
            .cable("stands:elements", "copy:elements")
            .cable("white:first", "copy:color")
            .cable("copy:copies", "render:mesh");
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        bytes(plan.read_buffer("render", "image", None).unwrap())[4 * 40..4 * 41].to_vec()
    };
    assert_eq!(center(1.), [255; 4]);
    assert_eq!(center(0.4), [255, 255, 255, 102]);
    assert_eq!(center(0.), [0; 4]);
}

struct Desk(LiveGraph);

impl Desk {
    async fn new(scene: &Scene) -> Self {
        Self(editor().await.live(&scene.graph()).unwrap())
    }

    fn show(&mut self, scene: &Scene, id: &str) -> (BTreeMap<String, Values>, Value) {
        let graph = scene.graph();
        let all: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        self.0.update(&graph).unwrap();
        self.0.refresh_at(&all, Duration::ZERO).unwrap();
        let card = self.0.displays(&[id.into()]).unwrap()[id].clone();
        assert_eq!(card["error"], Value::Null, "{card}");
        (self.0.results().clone(), card["widgets"].clone())
    }
}

fn says(card: &Value, words: &str) -> bool {
    match card {
        Value::Object(entries) => {
            entries.get("text").is_some_and(|text| text == words)
                || entries.values().any(|entry| says(entry, words))
        }
        Value::Array(items) => items.iter().any(|item| says(item, words)),
        _ => false,
    }
}

#[tokio::test]
async fn a_missing_input_gives_no_picture_and_says_which_one() {
    let things = [thing(json!({"divisions":1}), json!({}), [1., 0.5, 0.2])];
    let whole = Scene::new(json!({"frame":[64, 36]}), json!({}), &things)
        .node("none", "empty", json!({}))
        .node("pin", "vectors", json!({"value":[[0, 0, 0.5]]}))
        .node("project", "project", json!({}))
        .cable("camera:camera", "project:camera")
        .cable("pin:first", "project:points")
        .cable("render:depth", "project:depthMap");
    let mut desk = Desk::new(&whole).await;
    let mut look = |scene: &Scene, words: &str| {
        let (results, card) = desk.show(scene, "render");
        let empty = Values::new();
        let render = results.get("render").unwrap_or(&empty);
        let missing = ["image", "depth"].map(|port| render.get(port).is_none_or(Value::is_null));
        assert_eq!(missing, [!words.is_empty(); 2], "{words}: {render:?}");
        assert!(words.is_empty() || says(&card, words), "{words}: {card}");
        results["project"].clone()
    };
    let pin = look(&whole, "");
    assert_eq!(pin["visible"], true);
    for (port, from, words) in [
        ("camera", "camera", "No camera"),
        ("mesh", "mesh", "No mesh"),
        ("lights", "light", "No light"),
    ] {
        let port = format!("render:{port}");
        let lost = look(&whole.clone().cable(&format!("none:{from}"), &port), words);
        assert_eq!(lost["visible"], Value::Null, "{words}");
        assert_eq!(lost["position"], pin["position"], "{words}");
        assert_eq!(look(&whole, ""), pin);
    }
    let hole = whole.clone().cable("none:mesh", "meshes:in1");
    look(&hole.cable("meshes:value", "render:mesh"), "No mesh");
    look(&whole.clone().without("render:camera"), "No camera");
    look(&whole.clone().without("render:mesh"), "No mesh");
}

#[tokio::test]
async fn extreme_inputs_give_an_empty_picture_or_a_right_one() {
    let mut engine = library().await;
    let mut covered = |name: &str, camera: Value, mesh: Value, place: Value| {
        let mut camera = camera;
        camera["frame"] = json!([64, 36]);
        let scene = Scene::new(camera, json!({}), &[thing(mesh, place, [1., 0.5, 0.2])]);
        let shot = shoot(&mut engine, &scene);
        let far = shot.world.camera["far"].as_f64().unwrap();
        for (pixel, &depth) in shot.image.chunks(4).zip(&shot.depth) {
            assert!(depth.is_finite(), "{name}: {depth}");
            assert!(pixel[3] > 0 || f64::from(depth) >= far.min(3e38), "{name}");
        }
        shot.image
            .iter()
            .skip(3)
            .step_by(4)
            .filter(|&&alpha| alpha > 0)
            .count()
    };
    let cube = json!({"width":2,"height":2,"depth":2,"divisions":1});
    let none = json!({});
    let whole = covered("plain", none.clone(), cube.clone(), none.clone());
    assert!(whole > 100);
    let scale = |n: f64| json!({"scale":[n, n, n]});
    for (name, camera, place) in [
        (
            "behind the camera",
            none.clone(),
            json!({"position":[10,8,14]}),
        ),
        (
            "beyond the far plane",
            json!({"clip":[0.1,5]}),
            none.clone(),
        ),
        ("no size", none.clone(), scale(0.)),
        ("too small", none.clone(), scale(1e-12)),
        ("far away", none.clone(), json!({"position":[1e300,0,0]})),
        ("too large", none.clone(), scale(1e200)),
        ("walls beyond the far plane", none.clone(), scale(1e12)),
    ] {
        assert_eq!(covered(name, camera, cube.clone(), place), 0, "{name}");
    }
    for (name, camera, place) in [
        ("inside out", none.clone(), scale(-1.)),
        ("no limit", json!({"clip":[1e-300,1e39]}), none.clone()),
        (
            "a long way off",
            json!({"eye":[1e7 + 5.,4,7],"target":[1e7,0,0]}),
            json!({"position":[1e7,0,0]}),
        ),
    ] {
        assert_eq!(covered(name, camera, cube.clone(), place), whole, "{name}");
    }
    for (name, mesh, place) in [
        ("a flat transform", cube.clone(), json!({"scale":[1,0,1]})),
        (
            "a flat mesh",
            json!({"width":0,"height":2,"depth":2,"divisions":1}),
            none.clone(),
        ),
    ] {
        let count = covered(name, none.clone(), mesh, place);
        assert!(count > 30 && count < whole, "{name}: {count}");
    }
    let sheet = json!({"shape":"Plane","width":50,"height":40});
    let edge = covered("edge", json!({"eye":[9,0,0]}), sheet, none.clone());
    assert_eq!(edge, 0);
    let camera = json!({"eye":[0,0,1],"target":[0.3,0.1,0]});
    let inside = covered("eye on a face", camera, cube, none);
    assert_eq!(inside, 64 * 36);
}

async fn every_size_fits_the_frame_of_its_camera(mut engine: Engine) {
    let things = [thing(
        json!({"width":2,"height":2,"depth":2,"divisions":1}),
        json!({}),
        [1., 0.5, 0.2],
    )];
    for (frame, sizes) in [
        ([1.5, 1.], [[2, 1], [2, 1], [2, 1]]),
        ([333., 1000.], [[333, 1000], [167, 502], [83, 249]]),
        ([1920., 1080.], [[1920, 1080], [960, 540], [480, 270]]),
        ([1279., 717.], [[1279, 717], [640, 359], [319, 179]]),
        ([1., 1.], [[1, 1], [1, 1], [1, 1]]),
        ([0.1, 0.4], [[1, 4], [1, 4], [1, 4]]),
        ([4096., 3.], [[4096, 3], [2731, 2], [1365, 1]]),
    ] {
        for (size, [width, height]) in ["Full", "Half", "Quarter"].into_iter().zip(sizes) {
            let scene = Scene::sized(size, json!({"frame":frame}), json!({}), &things)
                .node("pins", "vectors", json!({"value":[[0, 0, 1], [0, 0, -1]]}))
                .node("project", "project", json!({}))
                .cable("camera:camera", "project:camera")
                .cable("pins:value", "project:points")
                .cable("render:depth", "project:depthMap");
            let shot = shoot(&mut engine, &scene);
            let at = format!("{frame:?} {size}");
            assert_eq!([shot.width, shot.height], [width, height], "{at}");
            if width * height < 25_000 {
                compare(&shot, &[things[0].color], &at);
            }
            let visible = &shot.results["project"]["visible"];
            assert_eq!(visible[0], true, "{at}");
            assert!(visible[1].is_boolean(), "{at}");
            assert!(height < 100 || visible[1] == false, "{at}");
        }
    }
}

#[tokio::test]
async fn what_would_take_too_long_is_refused_in_words() {
    let ball = json!({"shape":"Sphere","divisions":32});
    let things = [thing(ball, json!({}), [1., 0.5, 0.2])];
    let scene = |camera: Value, count: usize| {
        Scene::new(camera, json!({}), &things)
            .node("crowd", "crowd", json!({"count":count}))
            .cable("crowd:places", "stage:places")
    };
    let small = json!({"frame":[64, 36]});
    let mut desk = Desk::new(&scene(small.clone(), 1)).await;
    let mut error = |scene: &Scene| {
        desk.0.update(&scene.graph()).unwrap();
        let ids = ["render".to_string()];
        desk.0.refresh_at(&ids, Duration::ZERO).unwrap();
        desk.0.errors().get("render").cloned().unwrap_or_default()
    };
    assert_eq!(error(&scene(small.clone(), 1)), "");
    let found = error(&scene(small.clone(), 342));
    assert!(found.contains("There are too many triangles."), "{found}");
    let found = error(&scene(json!({"frame":[7681, 4320]}), 1));
    assert!(found.contains("The picture is too large."), "{found}");
    assert_eq!(error(&scene(small, 1)), "");
}

#[tokio::test]
async fn the_picture_lies_over_another_without_a_rim_and_works_as_a_mask() {
    let mut engine = library().await;
    let white = [1.; 3];
    let orange = [0.95, 0.5, 0.25];
    let mut over = |color: Vec3| {
        let things: Vec<_> = things()[1..3]
            .iter()
            .map(|one| thing(one.mesh.clone(), one.place.clone(), color))
            .collect();
        let scene = Scene::new(json!({"frame":[160, 90]}), json!({"fill":1}), &things)
            .node(
                "wall",
                "mesh",
                json!({"shape":"Plane","width":60,"height":60}),
            )
            .node("white", "material", json!({}))
            .node("backdrop-wall", "object", json!({}))
            .node("backdrop", "render", json!({}))
            .cable("sun:lights", "backdrop:lights")
            .cable("camera:camera", "backdrop:camera")
            .cable("wall:mesh", "backdrop-wall:mesh")
            .cable("white:material", "backdrop-wall:material")
            .cable("backdrop-wall:object", "backdrop:mesh")
            .node("both", "composite", json!({}))
            .cable("render:image", "both:foreground")
            .cable("backdrop:image", "both:background")
            .node("cut", "mask", json!({}))
            .cable("backdrop:image", "cut:image")
            .cable("render:image", "cut:mask");
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        ["render", "both", "cut"].map(|node| bytes(plan.read_buffer(node, "image", None).unwrap()))
    };
    let [_, both, _] = over(white);
    assert!(both.iter().all(|&level| level == 255));
    let [picture, both, cut] = over(orange);
    let mut soft = 0;
    for ((front, both), cut) in picture.chunks(4).zip(both.chunks(4)).zip(cut.chunks(4)) {
        let alpha = f64::from(front[3]) / 255.;
        soft += usize::from(alpha > 0. && alpha < 1.);
        for (level, share) in both.iter().zip(orange) {
            let expected = 255. * (1. + (share - 1.) * alpha);
            assert!(
                (f64::from(*level) - expected).abs() <= 1.,
                "{front:?}: {both:?}"
            );
        }
        assert_eq!([both[3], cut[3]], [255, front[3]]);
    }
    assert!(soft > 100, "{soft}");
}

fn part<'a>(tree: &'a Value, action: &str) -> Option<&'a Value> {
    match tree {
        Value::Object(map) => {
            let named = |key| {
                map.get(key)
                    .is_some_and(|event: &Value| event["name"] == action)
            };
            if named("drag") || named("press") {
                return Some(tree);
            }
            map.values().find_map(|value| part(value, action))
        }
        Value::Array(list) => list.iter().find_map(|value| part(value, action)),
        _ => None,
    }
}

#[tokio::test]
async fn the_lamp_goes_where_the_pointer_points() {
    const DISH: f64 = 98.;
    let scene = |light: &Values| Scene::default().node("lamp", "light", json!(light));
    let mut light = Values::new();
    let mut desk = Desk::new(&scene(&light)).await;
    let lamp = |card: &Value| {
        let dish = &part(card, "light").unwrap()["canvas"]["commands"];
        let bead = |one: &&Value| one["radius"] == 7 && one["width"] == 14;
        let bead = dish.as_array().unwrap().iter().find(bead).unwrap();
        ["x", "y"].map(|key| bead[key].as_f64().unwrap() + 7. - DISH / 2.)
    };
    for pointer in [
        [0., 0.],
        [20., -10.],
        [-15., 25.],
        [31., 2.],
        [-1., -31.],
        [0., 12.],
        [36., 10.],
        [-20., -34.],
        [3., 39.],
        [200., -150.],
    ] {
        let (_, card) = desk.show(&scene(&light), "lamp");
        let [x, y] = pointer.map(|n| 0.5 + n / DISH);
        let data = &part(&card, "light").unwrap()["drag"]["data"];
        let event = json!({"gesture":"drag","x":x,"y":y,"dx":0,"dy":0,"begin":true,"data":data});
        let patch = desk.0.ui_action("lamp", "light", &event).unwrap();
        assert_eq!(patch.len(), 2, "{patch:?}");
        light.extend(patch);
        let (results, card) = desk.show(&scene(&light), "lamp");
        let found = lamp(&card);
        let reach = pointer[0].hypot(pointer[1]);
        let expected = pointer.map(|n| n * f64::min(1., 41. / reach.max(1.)));
        let off = (found[0] - expected[0]).hypot(found[1] - expected[1]);
        assert!(off < 0.8, "{pointer:?}: {found:?}");
        let toward = vec3(&results["lamp"]["light"]["toward"]);
        assert!((length(toward) - 1.).abs() < 1e-8);
        if reach < 31. {
            assert!((32. * toward[0] - found[0]).abs() < 0.1);
            assert!((-32. * toward[1] - found[1]).abs() < 0.1);
        }
    }
    let wired = scene(&light)
        .node("angle", "fixed", json!({"value":75}))
        .cable("angle:value", "lamp:around");
    let (_, card) = desk.show(&wired, "lamp");
    let dish = part(&card, "light").unwrap();
    assert!(dish["drag"].is_null());
    assert!(dish["canvas"].to_string().contains("#78edcb"));
    let event = json!({"gesture":"press","x":0.5,"y":0.5,"data":dish["press"]["data"]});
    let patch = desk.0.ui_action("lamp", "light", &event).unwrap();
    assert!(patch.is_empty(), "{patch:?}");
}

#[tokio::test]
async fn the_card_draws_every_state_within_its_limits() {
    fn canvases<'a>(value: &'a Value, found: &mut Vec<&'a Vec<Value>>) {
        match value {
            Value::Object(entries) => {
                if let Some(Value::Array(commands)) = entries.get("commands") {
                    found.push(commands);
                }
                entries.values().for_each(|value| canvases(value, found));
            }
            Value::Array(items) => items.iter().for_each(|value| canvases(value, found)),
            _ => {}
        }
    }
    let marble = json!({"shape":"Sphere","width":0.25,"height":0.25,"depth":0.25,"divisions":2});
    let crowd = |camera: Value, light: Value, count: usize| {
        let marble = [thing(marble.clone(), json!({}), [1., 0.5, 0.2])];
        Scene::new(camera, light, &marble)
            .node("crowd", "crowd", json!({"count":count}))
            .cable("crowd:places", "stage:places")
    };
    let none = json!({});
    let bare = Scene::default().node("render", "render", none.clone());
    let mut desk = Desk::new(&bare).await;
    for (name, scene, words) in [
        ("no cables", bare, "No camera"),
        (
            "a crowd",
            crowd(none.clone(), none.clone(), 600),
            "1920 × 1080",
        ),
        (
            "nothing",
            crowd(none.clone(), none.clone(), 0),
            "Nothing in view",
        ),
        (
            "one pixel",
            crowd(json!({"frame":[1, 1]}), none.clone(), 9),
            "1 × 1",
        ),
        (
            "a strip",
            crowd(json!({"frame":[4096, 3]}), none.clone(), 600),
            "4096 × 3",
        ),
        (
            "a post",
            crowd(json!({"frame":[3, 2000]}), none.clone(), 600),
            "3 × 2000",
        ),
        (
            "light from right behind",
            crowd(
                json!({"eye":[0,0,9]}),
                json!({"around":180,"above":0,"fill":0}),
                9,
            ),
            "1920 × 1080",
        ),
        (
            "too much fill",
            crowd(none.clone(), json!({"above":90,"fill":1}), 9),
            "1920 × 1080",
        ),
    ] {
        let (_, card) = desk.show(&scene, "render");
        assert!(says(&card, words), "{name}: {card}");
        let mut found = vec![];
        canvases(&card, &mut found);
        assert!(found.len() >= 2, "{name}");
        for commands in found {
            assert!(commands.len() < 1600, "{name}: {}", commands.len());
        }
    }
}

#[tokio::test]
async fn an_empty_pixel_is_no_wall_to_project() {
    let scene = |far: f64| {
        Scene::default()
            .node("render", "render", json!({}))
            .seen_from(json!({"frame":[64, 36],"clip":[0.1, far]}))
            .node("none", "empty", json!({}))
            .cable("none:meshes", "render:mesh")
            .node("pin", "vectors", json!({"value":[[0, 0, 0]]}))
            .node("project", "project", json!({}))
            .cable("camera:camera", "project:camera")
            .cable("pin:first", "project:points")
            .cable("render:depth", "project:depthMap")
    };
    let mut desk = Desk::new(&scene(1000.)).await;
    let (_, exact) = desk.show(&scene(1000.), "project");
    let (results, rounded) = desk.show(&scene(1000.1), "project");
    assert_eq!(results["project"]["visible"], true);
    assert_eq!(exact, rounded);
}

#[tokio::test]
async fn cards_keep_their_controls_and_tell_the_cause_when_the_gpu_refuses_a_program() {
    let mut engine = editor().await;
    engine
        .register(
            "backend",
            "process.env.GEMMA_RENDER = 'gpu'; export default { outputs: {}, execute: () => ({}) };",
        )
        .await
        .unwrap();
    for kind in ["shader", "tone-map", "image-pass"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    engine.register("wgsl", "export default { config: { text: '' }, outputs: { text: string() }, execute: ({ config }) => ({ text: config.text }) }").await.unwrap();
    let ids = ["render", "tone", "image"].map(String::from);
    let fine_image = "fn draw(at: vec2f) -> vec4f { return textureLoad(image0, vec2i(at), 0); }";
    let fine_shade = "fn shade(s: Surface) -> vec3f { return s.lit; }";
    let graph = |image: &str, shade: &str| -> Graph {
        let wire = |a: &str, port: &str, b: &str, to: &str| json!({"from":{"node":a,"port":port},"to":{"node":b,"port":to}});
        serde_json::from_value(json!({"nodes":[
            {"id":"lens","kind":"lens","config":{"frame":[32,24]}},
            {"id":"camera","kind":"camera"}, {"id":"mesh","kind":"mesh"},
            {"id":"text","kind":"wgsl","config":{"text":shade}}, {"id":"shader","kind":"shader"},
            {"id":"render","kind":"render"}, {"id":"tone","kind":"tone-map"},
            {"id":"image","kind":"image-pass","config":{"source":image}}
        ],"connections":[
            wire("lens","lens","camera","lens"),
            wire("camera","camera","render","camera"), wire("mesh","mesh","render","mesh"),
            wire("text","text","shader","source"), wire("shader","shader","render","shader"),
            wire("render","frame","tone","frame"), wire("tone","image","image","image")
        ]}))
        .unwrap()
    };
    let mut live = engine.live(&graph(fine_image, fine_shade)).unwrap();
    let mut presenter = gemma::Presenter::default();
    let own = format!("fn passPixel() {{}}\n{fine_image}");
    let broken = "const glow = 1.0;\nfn shade(s: Surface) -> vec3f { return s.lit * glow + glov; }";
    for (image, shade, failed, cause) in [
        (fine_image, fine_shade, &[][..], ""),
        (
            &own,
            fine_shade,
            &["image"][..],
            "redeclaration of 'passPixel'",
        ),
        (fine_image, fine_shade, &[], ""),
        (
            fine_image,
            broken,
            &["render", "tone", "image"],
            "unresolved value 'glov'",
        ),
        (fine_image, fine_shade, &[], ""),
    ] {
        live.update(&graph(image, shade)).unwrap();
        live.refresh_at(&ids, Duration::ZERO).unwrap();
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        for (id, control) in [
            ("render", "size"),
            ("tone", "exposure"),
            ("image", "source"),
        ] {
            let card = &frame.displays[id];
            assert_eq!(card["error"], Value::Null, "{id}: {card}");
            assert!(
                card["widgets"]
                    .to_string()
                    .contains(&format!("\"{control}\"")),
                "{id}: {card}"
            );
            let reason = card["media_error"].as_str().unwrap_or_default();
            if reason.contains("There is no WebGPU adapter") {
                let note = "NOT CHECKED on a GPU: there is no WebGPU adapter\n";
                std::io::Write::write_all(&mut std::io::stderr(), note.as_bytes()).unwrap();
                return;
            }
            assert_eq!(!reason.is_empty(), failed.contains(&id), "{id}: {reason}");
            assert!(
                reason.contains(cause) || !failed.contains(&id),
                "{id}: {reason}"
            );
            assert_eq!(
                says(&card["widgets"], cause),
                failed.contains(&id),
                "{id}: {card}"
            );
        }
    }
}
