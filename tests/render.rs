use crate::common::{graphics, library_node, needs_graphics, wired};
use crate::{patience::until, shown::look};
use gemma::{CompiledGraph, Engine, Graph, LiveGraph, MediaBuffer, Values};
use gemma_measure::{
    Vec3, add, length,
    sight::{BLUR, CORNERS, Hit, Picture, Seen, World, compare, display, linear, range},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    ops::Deref,
    time::Duration,
};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const CAMERA: &str = "
    import { cameraShape, createCamera, lenses, optics, stand } from 'ROOT/libraries/scene/view.ts';
    export default {
        settings: Object.fromEntries(Object.entries({ ...stand, projection: lenses[0], viewAngle: optics.angle, orthoHeight: optics.height, frame: optics.frame, clipping: optics.clip })
            .map(([name, value]) => [name, setting(any(), value)])),
        outputs: { camera: cameraShape },
        execute: ({ config: { projection, viewAngle, orthoHeight, clipping, ...rest } }) => ({
            camera: createCamera({ ...rest, up: [0, 1, 0], lens: projection, angle: viewAngle, height: orthoHeight, clip: clipping }),
        }),
    };";
const MESH: &str = "
    import { surfaceOf } from 'ROOT/libraries/scene/primitives.ts';
    import { Surface } from 'ROOT/libraries/scene/surface.ts';
    export default {
        settings: {
          shape: setting(string(), 'Box'),
          width: setting(number(), 100),
          height: setting(number(), 100),
          depth: setting(number(), 100),
          divisions: setting(number(), 16),
        }, outputs: { mesh: Surface },
        execute: ({ config: { shape, width, height, depth, divisions } }) => ({
            mesh: surfaceOf(shape, [width, height, shape === 'Plane' ? 0 : depth], divisions),
        }),
    };";
const PLACE: &str = "
    import { transform, transforms, setting, array, number } from '@gemma/core';
    export default {
        settings: {
          position: setting(array(number()), [0, 0, 0]),
          rotation: setting(array(number()), [0, 0, 0]),
          scale: setting(array(number()), [1, 1, 1]),
          pivot: setting(array(number()), [0, 0, 0]),
        }, outputs: { transform: transform(3) },
        execute: ({ config }) => ({ transform: transforms.from(config) }),
    };";
const PROJECT: &str = "
    import { cameraShape, covered, project } from 'ROOT/libraries/scene/view.ts';
    export default {
        inputs: { camera: cameraShape, points: array(vector(3)), depthMap: texture() },
        outputs: { screen: array(vector(2)), depth: array(number()), visible: array(boolean()) },
        execute({ inputs: { camera, points, depthMap } }) {
            const depths = readBuffer(depthMap, 'r32f'), { frame: [width, height] } = camera, seen = points.map(point => project(camera, point));
            return {
                screen: seen.map(({ position: [x, y] }) => [x - width / 2, height / 2 - y]), depth: seen.map(({ depth }) => depth),
                visible: seen.map(spot => spot.state === 'visible' && !covered(camera, depthMap.texture, depths, spot)),
            };
        },
    };";
const COPIES: &str = "
    import { Surface } from 'ROOT/libraries/scene/surface.ts';
    import { copied } from 'ROOT/libraries/scene/copies.ts';
    export default { settings: { places: setting(array(any()), []) },
        inputs: { original: Surface },
        outputs: { copies: any() },
        execute: ({ inputs: { original }, config: { places } }) => ({ copies: copied(original, places, 'Origin').copies }),
    };";
const GAPS: &str = "
    import { Surface } from 'ROOT/libraries/scene/surface.ts';
    export default {
        inputs: { mesh: Surface }, outputs: { meshes: array(union(Surface, literal(null))) },
        execute: ({ inputs: { mesh } }) => ({ meshes: [mesh, null] }),
    };";
const EMPTY: &str = "
    import { Surface } from 'ROOT/libraries/scene/surface.ts';
    import { cameraShape } from 'ROOT/libraries/scene/view.ts';
    import { lightShape } from 'ROOT/libraries/scene/shapes.ts';
    export default {
        outputs: { camera: cameraShape, mesh: Surface, light: lightShape, meshes: array(Surface) },
        execute: () => ({ camera: null, mesh: null, light: null, meshes: [] }),
    };";
const STAGE: &str = "
    import { transform, vector, setting, array, any, input, optional } from '@gemma/core';
    import { Surface } from 'ROOT/libraries/scene/surface.ts';
    import { objectShape } from 'ROOT/libraries/scene/shapes.ts';
    const painted = (mesh, color) => {
        const columns = Object.keys(mesh.mesh).map(key => [key, readBuffer(mesh, key)]);
        return createMesh({ ...mesh.mesh, color: vector(3) }, { ...Object.fromEntries(columns),
            color: Array.from({ length: 3 * mesh.vertices }, (_, i) => color[i % 3]) });
    };
    export default {
        settings: { colors: setting(array(any()), []) },
        inputs: { mesh: () => input(optional(Surface), null), place: () => input(optional(transform(3)), null) },
        outputs: { objects: array(objectShape) },
        execute: ({ inputs, config: { colors } }) => ({ objects: colors.map((color, i) =>
            ({ geometry: painted(inputs.mesh[i], color), placement: inputs.place[i] })) }),
    };";
const LIGHTS: &str = "
    import { lightFrom, lightShape } from 'ROOT/libraries/scene/shapes.ts';
    export default {
        settings: {
          rotation: setting(number(), -20),
          tilt: setting(number(), 50),
          fill: setting(number(), 0.15),
          size: setting(number(), 0),
          detail: setting(number(), 1),
          corners: setting(boolean(), false),
          lamp: setting(any()),
          dark: setting(number(), 0),
        }, outputs: { lights: array(lightShape) },
        execute: ({ config: { rotation, tilt, fill, size, detail, corners, lamp: position, dark } }) => ({ lights: [
            { toward: lightFrom(rotation, tilt), color: [1, 1, 1], intensity: 1 - fill, size, shadows: size > 0, detail },
            { color: [1, 1, 1], intensity: fill, corners },
            ...(position ? Array.from({ length: 1 + dark }, (_, i) => ({ position, toward: lightFrom(rotation, tilt), cone: 360, color: [1, 1, 1], intensity: i ? 0 : 1, size, shadows: true, detail })) : []),
        ] }),
    };";
const SPOTS: &str = "
    import { transform, transforms, setting, array, any, vector } from '@gemma/core';
    import { Surface, surfacePoints } from 'ROOT/libraries/scene/surface.ts';
    export default { settings: { spots: setting(array(any()), []) },
        inputs: { mesh: Surface, place: transform(3) },
        outputs: { points: array(vector(3)) },
        execute({ inputs, config }) {
            const find = surfacePoints(inputs.mesh);
            return { points: config.spots.map(spot => transforms.point(inputs.place, find(...spot).position)) };
        },
    };";

const OBJECTS: &str = "export default {
    inputs: { a: union(any(), array(any())), b: union(any(), array(any())), c: union(any(), array(any())) }, outputs: { objects: any() },
    execute: ({ inputs }) => ({ objects: Object.values(inputs).filter(Boolean).map(geometry => ({ geometry })) }),
}";
const PICTURED: &str = "export default {
    inputs: { lines: union(any(), array(any())) }, outputs: { objects: any() },
    execute: ({ inputs: { lines: geometry } }) => ({ objects: withGaps([null, {
        geometry, material: { tint: [1, 1, 1, 1], image: createTexture({ width: 1, height: 1 }, () => new Uint8Array(4)) },
    }]) }),
}";
const STANDS: &str = "export default {
    settings: { stands: setting(array(any()), []) },
    outputs: { elements: array(struct({ position: vector(3), rotation: vector(3), scale: number() })), positions: array(vector(3)) },
    execute: ({ config: { stands } }) => ({
        elements: stands.map(([position, turn, scale = 1]) => ({ position, rotation: [0, turn, 0], scale })),
        positions: stands.map(([position]) => position),
    }),
}";
const STRINGS: &str = "
    import { linesShape } from 'ROOT/libraries/scene/shapes.ts';
    export default {
        settings: { points: setting(array(any()), []), links: setting(array(any()), []), width: setting(number(), 1), opacity: setting(number(), 1) },
        outputs: { lines: linesShape },
        execute: ({ config: { points, links, width, opacity } }) => ({ lines: {
            points: createPoints({ position: vector(3) }, { position: points.flat() }), width,
            links: createPoints({ from: number(), to: number(), opacity: number() },
                { from: links.map(link => link[0]), to: links.map(link => link[1]), opacity: links.map(() => opacity) }),
        } }),
    };";
const ROOM: &str = "
    import { transforms, array } from '@gemma/core';
    import { surfaceOf } from 'ROOT/libraries/scene/primitives.ts';
    import { lightShape, objectShape } from 'ROOT/libraries/scene/shapes.ts';
    export default {
        outputs: { objects: array(objectShape), lights: array(lightShape) },
        execute() {
            const halves = Array.from({ length: 128 }, (_, i) => i % 16 < 8 ? [0, 0.5, 0, 1] : [4, 0, 0, 1]).flat();
            const image = createTexture({ width: 16, height: 8, format: 'rgba16f' }, Float16Array.from(halves));
            return { lights: [{ color: [1, 1, 1], intensity: 0.5, image }], objects: [-45, 0, 45].map((turn, i) => ({
                geometry: surfaceOf('Plane', [100, 100, 0], 1), material: { tint: [1, 1, 1, 1], roughness: turn ? 0 : 1, metal: turn ? 1 : 0 },
                placement: transforms.from({ position: [100 * i - 100, 0, 0], rotation: [0, turn, 0], scale: [1, 1, 1], pivot: [0, 0, 0] }),
            })) };
        },
    };";
const WRAPPED: &str = "
    import { transforms, array } from '@gemma/core';
    import { surfaceOf } from 'ROOT/libraries/scene/primitives.ts';
    import { lightShape, objectShape } from 'ROOT/libraries/scene/shapes.ts';
    export default {
        outputs: { objects: array(objectShape), lights: array(lightShape) },
        execute() {
            const picture = (...color) => createTexture({ width: 1, height: 1, format: 'rgba8' }, Uint8Array.of(...color, 255)), tilt = Math.asin(64 / 127);
            const ramp = createTexture({ width: 32, height: 1, format: 'r32f' }, Float32Array.from({ length: 32 }, (_, i) => i / 32));
            const looks = [
                [0, { roughness: 128 / 255 }], [0, { roughness: picture(128, 128, 128) }], [0, { roughness: 128 / 255, normalMap: picture(128, 128, 255) }],
                [tilt, {}], [0, { normalMap: picture(192, 128, 238) }], [0, { heightMap: ramp, height: -100 * Math.tan(tilt) }],
                [0, { heightMap: ramp, height: -50 * Math.tan(tilt), repeat: [2, 1] }], [0, { roughness: 1, metal: 1 }], [0, { metal: picture(255, 255, 255) }],
            ];
            return { lights: [{ color: [1, 1, 1], intensity: 1, toward: [0.36, 0.48, 0.8] }], objects: looks.map(([turn, look], i) => ({
                geometry: surfaceOf('Plane', [100, 100, 0], 1), material: { tint: [1, 0.5, 0.25, 1], ...look },
                placement: transforms.from({ position: [100 * i - 400, 0, 0], rotation: [0, turn * 180 / Math.PI, 0], scale: [1, 1, 1], pivot: [0, 0, 0] }),
            })) };
        },
    };";
const AIMS: &str = "export default {
    settings: { spots: setting(array(any()), []) },
    outputs: { spots: array(vector(2)) }, execute: ({ config: { spots } }) => ({ spots }),
}";
const SQUARES: &str = "
import { objectShape } from 'ROOT/libraries/scene/shapes.ts';
export default {
    settings: { squares: setting(array(any()), []), wall: setting(array(any()), []), tint: setting(array(number()), [1, 1, 1, 1]) },
    outputs: ({ wall }) => ({
        mesh: mesh({ position: vector(3), normal: vector(3), color: wall.length > 1 ? vector(wall.length) : number() }), object: objectShape,
    }),
    execute({ config: { squares, wall, tint } }) {
        const position = [], normal = [], color = [], size = wall.length;
        const square = (x, z, colors) => [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]].forEach(([u, v], i) => {
            position.push(100 * (x + u), 100 * v, 100 * z);
            normal.push(0, 0, 1);
            color.push(...colors[i % 3].slice(0, size));
        });
        squares.forEach((colors, i) => {
            square(i, 1, colors);
            square(i, 0, [wall, wall, wall]);
        });
        const attributes = { position: vector(3), normal: vector(3), color: size > 1 ? vector(size) : number() };
        const mesh = createMesh(attributes, { position, normal, color });
        return { mesh, object: { geometry: mesh, material: { tint } } };
    },
}";

async fn prepare(mut engine: Engine, kind: &str) -> Engine {
    engine.register(kind, library_node(kind)).await.unwrap();
    let own = [
        ("camera", CAMERA),
        ("mesh", MESH),
        ("place", PLACE),
        ("project", PROJECT),
        ("copies", COPIES),
        ("gaps", GAPS),
        ("empty", EMPTY),
        ("stage", STAGE),
        ("lights", LIGHTS),
        ("spots", SPOTS),
        ("stands", STANDS),
        ("strings", STRINGS),
        ("aims", AIMS),
        ("room", ROOM),
        ("wrapped", WRAPPED),
        ("squares", SQUARES),
        ("objects", OBJECTS),
        ("pictured", PICTURED),
    ];
    for (kind, source) in own {
        let source = source.replace("ROOT", ROOT);
        engine.register(kind, source).await.unwrap();
    }
    engine
}

async fn library() -> Option<Engine> {
    checked(prepare(Engine::new().unwrap(), "render").await)
}

async fn editor() -> Option<Engine> {
    let prelude = include_str!("../src/prelude.ts");
    let engine = Engine::for_editor(prelude, Duration::from_secs(5)).unwrap();
    checked(prepare(engine, "render").await)
}

fn checked(mut engine: Engine) -> Option<Engine> {
    if !graphics() {
        return None;
    }
    let scene = Scene::new(json!({"frame":[8, 8]}), json!({}), &things());
    let mut plan = engine.compile(&scene.graph()).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("render", "image", None);
    drop(plan);
    match image {
        Ok(_) => Some(engine),
        Err(error) => needs_graphics(error),
    }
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
    nodes: Value,
    things: Vec<Thing>,
    light: Value,
}

impl Scene {
    fn new(camera: Value, light: Value, things: &[Thing]) -> Self {
        Self::staged(things)
            .node("render", "render", json!({}))
            .seen_from(camera)
            .lit(light)
            .cable("stage:objects", "render:object0")
    }

    fn staged(things: &[Thing]) -> Self {
        let colors: Vec<_> = things.iter().map(|thing| thing.color).collect();
        let mut scene = Self::default().node("stage", "stage", json!({"colors": colors}));
        for (i, thing) in things.iter().enumerate() {
            let [mesh, place] = ["mesh", "place"].map(|name| format!("{name}{i}"));
            scene = scene
                .node(&mesh, "mesh", thing.mesh.clone())
                .node(&place, "place", thing.place.clone())
                .cable(&format!("{mesh}:mesh"), &format!("stage:mesh{i}"))
                .cable(&format!("{place}:transform"), &format!("stage:place{i}"));
        }
        scene.things = things.to_vec();
        scene
    }

    fn seen_from(self, camera: Value) -> Self {
        self.node("camera", "camera", camera)
            .cable("camera:camera", "render:camera")
    }

    fn lit(mut self, light: Value) -> Self {
        self.light = light.clone();
        self.node("lights", "lights", light)
            .cable("lights:lights", "render:light0")
    }

    fn node(mut self, id: &str, kind: &str, config: Value) -> Self {
        self.nodes[id]["kind"] = kind.into();
        self.nodes[id]["settings"] = config;
        self
    }

    fn cable(mut self, from: &str, to: &str) -> Self {
        let (node, port) = to.split_once(':').unwrap();
        self.nodes[node]["inputs"][port] = from.replace(':', ".").into();
        self
    }

    fn without(mut self, port: &str) -> Self {
        let (node, port) = port.split_once(':').unwrap();
        let inputs = self.nodes[node]["inputs"].as_object_mut().unwrap();
        inputs.remove(port);
        self
    }

    fn opened(mut self, id: &str, port: &str) -> Self {
        self.nodes[id]["inputs"][port] = Value::Null;
        self
    }

    fn graph(&self) -> Graph {
        wired(self.nodes.clone(), [])
    }
}

struct Shot {
    picture: Picture,
    results: BTreeMap<String, Values>,
}

impl Deref for Shot {
    type Target = Picture;

    fn deref(&self) -> &Picture {
        &self.picture
    }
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

fn world(plan: &mut CompiledGraph, results: &BTreeMap<String, Values>, scene: &Scene) -> World {
    let number = |key: &str, default: f64| scene.light[key].as_f64().unwrap_or(default);
    let [rotation, tilt] =
        [("rotation", -20.), ("tilt", 50.)].map(|(k, n)| number(k, n) * PI / 180.);
    let camera = &results["camera"]["camera"];
    let lens = |key: &str| camera[key].as_f64().unwrap();
    let perspective = camera["lens"] == "Perspective";
    let mut world = World {
        axes: ["eye", "right", "up", "forward"].map(|key| vec3(&camera[key])),
        frame: [0, 1].map(|k| camera["frame"][k].as_f64().unwrap()),
        perspective,
        half: if perspective {
            (lens("angle") / 2.).to_radians().tan()
        } else {
            lens("height") / 2.
        },
        clip: ["near", "far"].map(lens),
        triangles: Vec::new(),
        light: [
            rotation.sin() * tilt.cos(),
            tilt.sin(),
            rotation.cos() * tilt.cos(),
        ],
        fill: number("fill", 0.15),
    };
    for thing in 0..scene.things.len() {
        let mesh = format!("mesh{thing}");
        let mut column = |key| floats(plan.read_buffer(&mesh, "mesh", Some(key)).unwrap());
        let columns = ["position", "normal", "face"].map(&mut column);
        let place = &results[&format!("place{thing}")]["transform"];
        let place = ["x", "y", "z", "origin"].map(|key| vec3(&place[key]));
        world.put(thing, columns.each_ref().map(Vec::as_slice), place);
    }
    world
}

fn shoot(engine: &mut Engine, scene: &Scene) -> Shot {
    let mut plan = engine.compile(&scene.graph()).unwrap();
    let results = plan.run().unwrap();
    let world = world(&mut plan, &results, scene);
    let image = &results["render"]["image"]["texture"];
    let [width, height] = ["width", "height"].map(|key| image[key].as_u64().unwrap() as usize);
    let picture = Picture {
        width,
        height,
        image: bytes(plan.read_buffer("render", "image", None).unwrap()),
        light: floats(
            plan.read_buffer("render", "image", Some("rgba16f"))
                .unwrap(),
        ),
        depth: floats(
            plan.read_buffer("render", "depthMap", Some("r32f"))
                .unwrap(),
        ),
        ids: floats(
            plan.read_buffer("render", "objectMap", Some("r32f"))
                .unwrap(),
        ),
        world,
    };
    assert_eq!(picture.image.len(), 4 * width * height);
    assert_eq!(
        [&picture.depth, &picture.ids].map(Vec::len),
        [width * height; 2]
    );
    Shot { picture, results }
}

fn things() -> Vec<Thing> {
    vec![
        thing(
            json!({"shape":"Plane","width":700,"height":700,"divisions":1}),
            json!({"position":[0,-100,0],"rotation":[-90,0,0]}),
            [0.6, 0.65, 0.7],
        ),
        thing(
            json!({"width":200,"height":240,"depth":160,"divisions":1}),
            json!({"position":[-90,30,-20],"rotation":[20,35,10]}),
            [0.95, 0.5, 0.25],
        ),
        thing(
            json!({"shape":"Sphere","width":180,"height":180,"depth":180,"divisions":4}),
            json!({"position":[140,-70,90],"rotation":[0,0,25],"scale":[1.3,0.6,1]}),
            [0.3, 0.6, 1.],
        ),
        thing(
            json!({"divisions":1}),
            json!({"position":[180,50,-140],"rotation":[0,-30,0],"scale":[-0.8,1.5,0.5],"pivot":[30,20,0]}),
            [1.2, -0.1, 0.5],
        ),
        thing(
            json!({"shape":"Plane","width":120,"height":120,"divisions":1}),
            json!({"position":[-200,60,160],"rotation":[10,200,0]}),
            [0.2, 0.8, 0.4],
        ),
    ]
}

#[tokio::test]
async fn light_above_white_stays_and_light_from_all_around_reaches_every_face() {
    let Some(mut engine) = library().await else {
        return;
    };
    let color = [1., 0.5, 0.];
    let plane = json!({"shape":"Plane","width":900,"height":900,"divisions":1});
    let scene = |light: Value| {
        let camera = json!({"position":[0,0,500],"target":[0,0,0],"frame":[4,4]});
        Scene::new(camera, light, &[thing(plane.clone(), json!({}), color)])
    };
    for level in [4., 0.15] {
        let scene = scene(json!({"rotation":180,"tilt":0,"fill":level,"corners":true}));
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        let image = floats(
            plan.read_buffer("render", "image", Some("rgba16f"))
                .unwrap(),
        );
        let expected = color.map(|c| level * linear(c));
        for (shown, n) in image.iter().zip([&expected[..], &[1.]].concat()) {
            assert!((f64::from(*shown) - n).abs() < 2e-3, "{:?}", &image[..4]);
        }
    }
}

#[tokio::test]
async fn less_light_from_all_around_gets_into_a_corner() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera = json!({"position":[0,0,500],"target":[0,0,0],"projection":"Orthographic","orthoHeight":128,"frame":[128,128]});
    let wall = |side: f64| {
        thing(
            json!({"shape":"Plane","width":400,"height":400,"divisions":1}),
            json!({"position":[side * 141.4214,0,141.4214],"rotation":[0,-45. * side,0]}),
            [0.3; 3],
        )
    };
    let mut row = |corners: bool| {
        let light = json!({"rotation":180,"tilt":0,"fill":1,"corners":corners});
        let scene = Scene::new(camera.clone(), light, &[wall(-1.), wall(1.)]);
        let shot = shoot(&mut engine, &scene);
        let level = |x: usize| f64::from(shot.light[4 * (128 * 64 + x)]) / linear(0.3);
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

#[tokio::test]
async fn a_picture_all_around_lights_what_is_dull_and_shows_in_a_mirror() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera = json!({"position":[0,0,500],"target":[0,0,0],"projection":"Orthographic","orthoHeight":100,"frame":[12,4]});
    let scene = Scene::default()
        .node("render", "render", json!({}))
        .node("room", "room", json!({}))
        .seen_from(camera)
        .cable("room:objects", "render:object0")
        .cable("room:lights", "render:light0");
    let mut plan = engine.compile(&scene.graph()).unwrap();
    plan.run().unwrap();
    let image = floats(
        plan.read_buffer("render", "image", Some("rgba16f"))
            .unwrap(),
    );
    for (x, expected) in [(1, [0., 0.25, 0.]), (5, [1., 0.125, 0.]), (9, [2., 0., 0.])] {
        let shown = &image[4 * (12 + x)..][..3];
        let mut pairs = shown.iter().zip(expected);
        let close = pairs.all(|(&n, m)| (n - m).abs() < 0.03 * m + 1e-4);
        assert!(close, "{x}: {shown:?}");
    }
}

#[tokio::test]
async fn pictures_of_a_material_act_like_the_numbers_and_slopes_they_show() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera = json!({"position":[0,0,500],"target":[0,0,0],"projection":"Orthographic","orthoHeight":100,"frame":[288,32]});
    let scene = Scene::default()
        .node("render", "render", json!({}))
        .node("wrapped", "wrapped", json!({}))
        .seen_from(camera)
        .cable("wrapped:objects", "render:object0")
        .cable("wrapped:lights", "render:light0");
    let mut plan = engine.compile(&scene.graph()).unwrap();
    plan.run().unwrap();
    let image = floats(
        plan.read_buffer("render", "image", Some("rgba16f"))
            .unwrap(),
    );
    let shown = |i: usize| &image[4 * (288 * 16 + 32 * i + 12)..][..3];
    for (known, like) in [(0, 1), (0, 2), (3, 4), (3, 5), (3, 6), (7, 8)] {
        let (known, like) = (shown(known), shown(like));
        let mut pairs = known.iter().zip(like);
        let close = pairs.all(|(a, b)| (a - b).abs() < 0.01 * a);
        assert!(close, "{known:?} {like:?}");
    }
    assert!(shown(3)[0] > 1.05 * shown(0)[0], "{image:?}");
}

#[tokio::test]
async fn without_a_light_from_all_around_the_sky_is_blue_above_and_brown_below() {
    let Some(mut engine) = library().await else {
        return;
    };
    let ball = thing(json!({"shape":"Sphere"}), json!({}), [1.; 3]);
    let camera = json!({"position":[0,0,500],"target":[0,0,0],"projection":"Orthographic","orthoHeight":100,"frame":[16,16]});
    let scene = Scene::new(camera, json!({}), &[ball]).without("render:light0");
    let shot = shoot(&mut engine, &scene);
    let [above, below] = [1, 14].map(|y| &shot.light[4 * (16 * y + 8)..][..3]);
    assert!(
        above[2] > 1.05 * above[0] && above[0] > below[0],
        "{above:?}"
    );
    assert!(below[0] > 1.1 * below[2] && below[2] > 0.05, "{below:?}");
}

#[tokio::test]
async fn a_shadow_has_a_smooth_edge_as_wide_as_its_distance() {
    let Some(mut engine) = library().await else {
        return;
    };
    let mut edge = |height: f64| {
        let flat = |size: f64, at: [f64; 3]| {
            thing(
                json!({"shape":"Plane","width":size,"height":size,"divisions":1}),
                json!({"position":at,"rotation":[-90,0,0]}),
                [1.; 3],
            )
        };
        let camera = json!({"position":[0,900,0],"target":[0,0,-1],"projection":"Orthographic","orthoHeight":20,"frame":[512, 16]});
        let things = [flat(4000., [0.; 3]), flat(300., [height, height, 0.])];
        let light = json!({"rotation":90,"tilt":45,"fill":0,"size":6});
        let shot = shoot(&mut engine, &Scene::new(camera, light, &things));
        let row: Vec<_> = (0..240)
            .map(|x| shot.light[4 * (512 * 8 + x)] / shot.light[4 * 512 * 8])
            .collect();
        let levels = [0, 1, 2].map(|part| {
            row.iter()
                .filter(|&&level| (level > 0.1) as usize + (level > 0.9) as usize == part)
                .count()
        });
        assert!(levels[0] > 50, "{levels:?}");
        let [even, odd] = [0, 1].map(|from| {
            let (pairs, _) = row[from..].as_chunks();
            pairs.iter().map(|[a, b]| a - b).sum::<f32>()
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
async fn every_pixel_shows_what_a_ray_through_it_meets_first() {
    let Some(mut engine) = library().await else {
        return;
    };
    let views = [
        ("from the corner", json!({}), json!({})),
        (
            "from below",
            json!({"position":[310,-420,530]}),
            json!({"rotation":70,"tilt":-35,"fill":0.1}),
        ),
        (
            "cut open",
            json!({"position":[140,160,410],"clipping":[290,610]}),
            json!({"rotation":-100,"tilt":10,"fill":0}),
        ),
        (
            "inside the ball",
            json!({"position":[150,-72,90],"target":[-90,30,-20],"clipping":[5,5000],"orthoHeight":150}),
            json!({"rotation":200,"tilt":100,"fill":0}),
        ),
    ];
    let things = things();
    let colors: Vec<_> = things.iter().map(|thing| thing.color).collect();
    let mut met = Seen::default();
    for (name, camera, light) in views {
        for lens in LENSES {
            let mut camera = camera.clone();
            camera["projection"] = json!(lens);
            camera["frame"] = json!([65, 37]);
            let shot = shoot(&mut engine, &Scene::new(camera, light.clone(), &things));
            let seen = compare(&shot, &colors, &format!("{lens} {name}"));
            assert!(seen.whole > 450, "{lens} {name}: {seen:?}");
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
            let size = random(30., 90.);
            thing(
                json!({"shape":"Sphere","width":size,"height":size,"depth":size,"divisions":2}),
                json!({"position":[random(-150., 150.), random(-100., 100.), random(-150., 150.)]}),
                [0; 3].map(|_| random(0., 1.)),
            )
        })
        .collect();
    let colors: Vec<_> = marbles.iter().map(|marble| marble.color).collect();
    let scene = Scene::new(json!({"frame":[65, 37]}), json!({}), &marbles);
    let seen = compare(&shoot(&mut engine, &scene), &colors, "marbles");
    assert!(seen.things.len() == 24 && seen.edges > 30, "{seen:?}");
}

#[tokio::test]
async fn a_slanted_edge_has_no_steps_however_bright_it_is() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera =
        json!({"position":[0,0,500],"projection":"Orthographic","orthoHeight":96,"frame":[96, 96]});
    let plane = json!({"shape":"Plane","width":300,"height":300,"divisions":1});
    for fill in [1., 8.] {
        for turn in [2., 92.] {
            let position = if turn > 90. {
                [-150, 0, 0]
            } else {
                [0, -150, 0]
            };
            let place = json!({"position":position,"rotation":[0,0,turn]});
            let light = json!({"rotation":180,"tilt":0,"fill":fill});
            let things = [thing(plane.clone(), place, [1.; 3])];
            let shot = shoot(&mut engine, &Scene::new(camera.clone(), light, &things));
            let shown = |x: usize, y: usize| {
                let at = 4 * if turn > 90. { 96 * x + y } else { 96 * y + x };
                display(f64::from(shot.light[at] * shot.light[at + 3]).min(1.))
            };
            for (x, y) in (4..91).flat_map(|x| (4..92).map(move |y| (x, y))) {
                let step = (shown(x, y) - shown(x + 1, y)).abs();
                assert!(step < 64., "{fill} {turn} at {x}, {y}: {step}");
            }
        }
    }
}

#[tokio::test]
async fn a_pin_on_a_face_keeps_its_pixel_and_hides_behind_surfaces() {
    let Some(mut engine) = library().await else {
        return;
    };
    let spots = json!([
        [0, 0.8, 0.7],
        [1, 0.3, 0.6],
        [2, 0.5, 0.5],
        [3, 0.7, 0.2],
        [4, 0.25, 0.8],
        [5, 0.5, 0.4]
    ]);
    let (mut open, mut own, mut other, mut unclear) = (0, 0, 0, 0);
    for (from, lens) in [7, 37].into_iter().zip(LENSES) {
        for turn in (from..360).step_by(60) {
            let things = [
                thing(
                    json!({"width":200,"height":240,"depth":160,"divisions":1}),
                    json!({"rotation":[12, turn, 5],"scale":[1, 0.8, 1.3]}),
                    [0.95, 0.5, 0.25],
                ),
                thing(
                    json!({"shape":"Sphere","width":160,"height":160,"depth":160,"divisions":4}),
                    json!({"position":[210, 120, 160]}),
                    [0.3, 0.6, 1.],
                ),
            ];
            let camera = json!({"projection":lens,"frame":[240, 135]});
            let scene = Scene::new(camera, json!({}), &things)
                .node("spots", "spots", json!({"spots":spots}))
                .node("project", "project", json!({}))
                .cable("mesh0:mesh", "spots:mesh")
                .cable("place0:transform", "spots:place")
                .cable("spots:points", "project:points")
                .cable("camera:camera", "project:camera")
                .cable("render:depthMap", "project:depthMap");
            let shot = shoot(&mut engine, &scene);
            let project = &shot.results["project"];
            for face in 0..6 {
                let [x, y] = [0, 1].map(|k| project["screen"][face][k].as_f64().unwrap());
                let position = [x + 120., 67.5 - y];
                let depth = project["depth"][face].as_f64().unwrap();
                let at = format!("{lens}, {turn} degrees, face {face} at {position:?}");
                let first = shot.world.look(position).unwrap();
                let [x, y] = position.map(|n| (n - 0.5).floor());
                let corners = CORNERS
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
                let [low, high] = range(corners.iter().map(|corner| corner.2.unwrap().depth));
                let slack = BLUR * (high - low) + 2e-6 * depth;
                assert!((even(found) - depth).abs() < slack, "{at}: {depth}");
                let [x, y] = position.map(f64::floor);
                let around =
                    (0..9).map(|k| [x + f64::from(k % 3) - 0.5, y + f64::from(k / 3) - 0.5]);
                if !around
                    .map(|[x, y]| shot.world.look([x, y]))
                    .all(|hit| hit.is_some_and(same))
                {
                    continue;
                }
                let pixel = shot.pixel(y as usize * shot.width + x as usize);
                for (level, share) in pixel.iter().zip(things[0].color) {
                    let expected = display(first.lit(linear(share)));
                    assert!(
                        (f64::from(*level) - expected).abs() <= 1.,
                        "{at}: {pixel:?}"
                    );
                }
            }
        }
    }
    let counts = [open, own, other, unclear];
    assert!(counts[..3].iter().all(|&count| count > 15), "{counts:?}");
    assert!(unclear < 15, "{counts:?}");
}

fn turned([x, y, z]: Vec3, degrees: f64) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [c * x + s * z, y, c * z - s * x]
}

fn same_shape(a: &Shot, b: &Shot) -> bool {
    let alone = |&i: &usize| {
        let far = (a.depth[i] - b.depth[i]).abs() > 2e-5 * a.depth[i];
        far || a.pixel(i)[3] != b.pixel(i)[3]
    };
    (0..a.depth.len()).filter(alone).count() * 500 < a.depth.len()
}

fn same_colors(a: &Shot, b: &Shot) -> bool {
    a.image
        .iter()
        .zip(&b.image)
        .all(|(a, b)| a.abs_diff(*b) <= 1)
}

#[tokio::test]
async fn a_list_draws_the_same_in_any_order_and_an_empty_one_draws_nothing() {
    let Some(mut engine) = library().await else {
        return;
    };
    let place = |x: f64, y: f64| json!({"position":[x, y, 0],"rotation":[0, 0.4 * x, 0]});
    let row = [
        ([-160., 0.], [0.9, 0.2, 0.1]),
        ([0., 40.], [0.1, 0.3, 0.9]),
        ([160., -40.], [0.2, 0.8, 0.4]),
    ];
    let mut row = row.map(|([x, y], color)| thing(json!({"divisions":1}), place(x, y), color));
    let scene = |row: &[Thing]| Scene::new(json!({"frame":[160, 90]}), json!({}), row);
    let whole = shoot(&mut engine, &scene(&row));
    let none = scene(&row)
        .node("none", "empty", json!({}))
        .cable("none:meshes", "render:object0");
    let none = shoot(&mut engine, &none);
    assert!(none.image.iter().all(|&level| level == 0));
    assert!(none.depth.iter().all(|&depth| depth == 100_000.));
    row.reverse();
    let reversed = shoot(&mut engine, &scene(&row));
    assert!(same_shape(&whole, &reversed) && same_colors(&whole, &reversed));
}

#[tokio::test]
async fn a_scene_looks_the_same_whatever_was_drawn_before() {
    let Some(mut engine) = library().await else {
        return;
    };
    let seen = |(x, detail): (usize, f64)| {
        let camera = json!({"position":[310 + x, 260, 530],"frame":[96, 54]});
        let light = json!({"size":3,"lamp":[120, 300, 200],"detail":detail});
        Scene::new(camera, light, &things())
    };
    let steps = [(0, 1.), (1, 1.), (3, 1.), (40, 1.), (40, 0.6)];
    let fresh = steps.map(|step| shoot(&mut engine, &seen(step)).light.clone());
    let mut live = engine.live(&seen(steps[0]).graph()).unwrap();
    for (step, fresh) in steps.into_iter().zip(fresh) {
        live.update(&seen(step).graph()).unwrap();
        live.refresh(&["render".into()]).unwrap();
        let light = live.read_buffer("render", "image", Some("rgba16f"));
        let light = floats(light.unwrap());
        let far = light
            .iter()
            .zip(&fresh)
            .filter(|(a, b)| (*a - *b).abs() > 0.02);
        assert!(far.count() < 8, "{step:?}");
    }
}

#[tokio::test]
async fn copies_show_like_the_same_things_set_up_one_by_one() {
    let Some(mut engine) = library().await else {
        return;
    };
    let gold = [1., 0.6, 0.2];
    let pose = [-0.5, 1.6, 1.2];
    let copies = [
        ([-200., -100., 50.], 25., 0.),
        ([-60., 50., -100.], -50., 0.25),
        ([120., -60., 0.], 140., 0.6),
        ([220., -100., 100.], 10., 0.9),
        ([200., 40., 300.], 0., 1.),
    ];
    for mesh in [
        json!({"divisions":1}),
        json!({"shape":"Sphere","divisions":4}),
        json!({"shape":"Plane","height":160,"divisions":1}),
    ] {
        {
            let things = copies.iter().map(|&(at, degrees, amount)| {
                let way = turned([30. * amount, 80. * amount, 0.], degrees);
                let part = |n: f64| 1. + (n - 1.) * amount;
                let place = json!({
                    "position":add(at, way, 1.),"rotation":[0, degrees, 0],"scale":pose.map(part),
                });
                thing(mesh.clone(), place, gold.map(part))
            });
            let things: Vec<_> = things.collect();
            let camera = json!({"viewAngle":32,"frame":[192, 108]});
            let single = Scene::new(camera, json!({"rotation":30}), &things);
            let places = things.iter().map(|thing| {
                let mut place = thing.place.clone();
                place["color"] = json!(thing.color);
                place
            });
            let places: Vec<_> = places.collect();
            let together = single
                .clone()
                .node("original", "mesh", mesh.clone())
                .node("copies", "copies", json!({"places":places}))
                .cable("original:mesh", "copies:original")
                .cable("copies:copies", "render:object0");
            let [single, together] = [single, together].map(|scene| shoot(&mut engine, &scene));
            let seen: BTreeSet<_> = single.ids.iter().map(|&id| id as usize).collect();
            assert_eq!(seen.len(), 6, "{mesh}: {seen:?}");
            assert!(same_shape(&single, &together), "{mesh}");
            assert!(same_colors(&single, &together), "{mesh}");
        }
    }
}

#[tokio::test]
async fn dots_and_lines_are_round_and_fade_when_they_are_smaller_than_a_pixel() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera = json!({"position":[0, 0, 1000],"projection":"Orthographic","orthoHeight":400,"frame":[96, 96]});
    let mut cover = |kind: &str, config: Value, depth: Option<f32>| {
        let output = if kind == "stands" {
            "elements"
        } else {
            "lines"
        };
        let scene = Scene::default()
            .node("render", "render", json!({}))
            .seen_from(camera.clone())
            .lit(json!({}))
            .node("drawn", kind, config)
            .cable(&format!("drawn:{output}"), "render:object0");
        let shot = shoot(&mut engine, &scene);
        if let Some(depth) = depth {
            let middle = 48 * 96 + 48;
            let [far, id] = [&shot.depth, &shot.ids].map(|map| map[middle]);
            assert!((far - depth).abs() < 1. && id == 1., "{kind} {far} {id}");
        }
        f64::from(shot.light.iter().skip(3).step_by(4).sum::<f32>())
    };
    let near = |found: f64, wanted: f64, share: f64| {
        assert!((found / wanted - 1.).abs() < share, "{found} {wanted}");
    };
    let ball = cover("stands", json!({"stands":[[[0, 0, 0], 0, 20]]}), Some(950.));
    near(ball, PI * 144., 0.01);
    let many = |i: u32| {
        [
            f64::from(i % 20) * 18.3 - 180.,
            f64::from(i / 20) * 31.7 - 150.,
        ]
    };
    let specks: Vec<_> = (0..200)
        .map(many)
        .map(|[x, y]| json!([[x, y, 0], 0, 0.2]))
        .collect();
    near(
        cover("stands", json!({"stands":specks}), None),
        50. * PI * 0.24 * 0.24,
        0.03,
    );

    let points = json!([[-100, 0, 0], [0, 0, 0], [0, 100, 0]]);
    let links = json!([[1, 1], [0, 1], [1, 2], [-1, 0], [2, 3], [0.5, 2]]);
    let bent = 2. * (24. * 12. + PI * 36.) - (36. + 0.75 * PI * 36.);
    for opacity in [1., 0.5, 0.] {
        let depth = (opacity == 1.).then_some(975.);
        let config = json!({"points":points,"links":links,"width":50,"opacity":opacity});
        let found = cover("strings", config, depth);
        assert!((found - bent * opacity).abs() < 6., "{found} {opacity}");
    }
    let ends: Vec<_> = (0..200)
        .map(many)
        .flat_map(|[x, y]| [json!([x, y, 0]), json!([x + 5., y + 24., 0])])
        .collect();
    let links: Vec<_> = (0..200).map(|i| [2 * i, 2 * i + 1]).collect();
    let hairs = cover(
        "strings",
        json!({"points":ends,"links":links,"width":0.4}),
        None,
    );
    let long = 5f64.hypot(24.) * 0.24;
    near(hairs, 200. * (long * 0.096 + PI * 0.048 * 0.048), 0.03);
}

#[tokio::test]
async fn a_pick_meets_the_first_thing_on_its_ray_one_tick_later() {
    if !graphics() {
        return;
    }
    let mut engine = prepare(Engine::new().unwrap(), "pick-object").await;
    let aimed = |scene: Scene, spots: &[[f64; 2]]| {
        scene
            .node("aims", "aims", json!({ "spots": spots }))
            .node("pick", "pick-object", json!({}))
            .cable("camera:camera", "pick:camera")
            .cable("aims:spots", "pick:position")
    };
    let spots: Vec<_> = (0..60)
        .map(|i| [f64::from(i * 37 % 97) - 47.7, f64::from(i * 23 % 55) - 26.7])
        .collect();
    let scene = Scene::staged(&things()).node("camera", "camera", json!({"frame":[97, 55]}));
    let mut plan = engine.compile(&scene.graph()).unwrap();
    let results = plan.run().unwrap();
    let world = world(&mut plan, &results, &scene);
    drop(plan);
    let mut live = engine
        .live(
            &aimed(scene, &spots)
                .cable("stage:objects", "pick:object0")
                .graph(),
        )
        .unwrap();
    live.step().unwrap();
    let pick = |live: &mut LiveGraph| {
        live.step().unwrap();
        live.refresh(&["pick".into()]).unwrap();
        live.results()["pick"].clone()
    };
    let found = pick(&mut live);
    let mut met = BTreeSet::new();
    for (i, [x, y]) in spots.iter().enumerate() {
        let hit = world.look([x + 48.5, 27.5 - y]);
        assert_eq!(found["over"][i], hit.is_some(), "{x} {y}");
        assert_eq!(found["item"][i].as_f64(), hit.map(|hit| hit.thing as f64));
        if let Some(hit) = hit {
            let (from, way) = world.ray([x + 48.5, 27.5 - y]);
            let place = vec3(&found["position"][i]);
            let away = length(add(place, add(from, way, hit.depth), -1.));
            assert!(away < 0.05, "{x} {y} {away}");
            met.insert(hit.thing);
        }
    }
    assert!(met.len() == 5 && found["over"].as_array().unwrap().contains(&json!(false)));

    let spots = [
        [-99., 3.],
        [101., 3.],
        [50., 101.],
        [52., -99.],
        [0., -150.],
        [900., 3.],
    ];
    let camera = json!({"position":[0, 0, 1000],"projection":"Orthographic","orthoHeight":400,"frame":[400, 400]});
    let points = json!([[-100, 100, 0], [0, 100, 0], [100, 100, 0]]);
    let places = [-100, 0, 100].map(|x| json!({"position":[x, 0, 0]}));
    let dots = json!({"stands":[[[-50, -100, 0], 0, 1], [[50, -100, 0], 0, 1]]});
    let scene = Scene::default()
        .node("camera", "camera", camera)
        .node(
            "box",
            "mesh",
            json!({"width":40,"height":40,"depth":40,"divisions":1}),
        )
        .node("copies", "copies", json!({ "places": places }))
        .cable("box:mesh", "copies:original")
        .node(
            "strings",
            "strings",
            json!({"points":points,"links":[[0, 1], [1, 2]],"width":4,"opacity":0.4}),
        )
        .node("dots", "stands", dots)
        .node("all", "objects", json!({}))
        .cable("copies:copies", "all:a")
        .cable("strings:lines", "all:b")
        .cable("dots:elements", "pick:object0")
        .cable("all:objects", "pick:object1");
    live.update(&aimed(scene, &spots).graph()).unwrap();
    live.reset().unwrap();
    let mut paused = || {
        live.refresh(&["pick".into()]).unwrap();
        live.results()["pick"].clone()
    };
    assert_eq!(paused()["over"], json!(vec![false; 6]));
    let found = paused();
    assert_eq!(found["objectNumber"], json!([1, 1, 1, 0, null, null]));
    assert_eq!(found["item"], json!([0, 0, 1, 0, null, null]));
    assert_eq!(found["copy"], json!([0, 2, 1, 1, null, null]));
}

#[tokio::test]
async fn a_mesh_brings_a_color_for_each_corner_and_no_alpha_takes_it_away() {
    let Some(mut engine) = library().await else {
        return;
    };
    let wall = [0., 0., 1., 1.];
    let squares = [
        ([[0.2, 0.4, 0.6, 1.]; 3], [51, 102, 153]),
        (
            [[1., 0., 0., 1.], [0., 1., 0., 1.], [0., 0., 1., 1.]],
            [179, 89, 179],
        ),
        ([[2., -1., 0.4, 1.]; 3], [255, 0, 102]),
        ([[1., 1., 1., 1.]; 3], [255; 3]),
        ([[1., 1., 1., 0.]; 3], [0, 0, 255]),
    ];
    let mut look = |size: usize, tint: Option<Vec3>| -> Vec<([u8; 3], f32)> {
        let corners = squares.map(|square| square.0);
        let camera = json!({"projection":"Orthographic","orthoHeight":100,"position":[250, 50, 500],"target":[250, 50, 0],"frame":[50, 10]});
        let mut squares = json!({"squares":corners,"wall":wall[..size]});
        if let Some([r, g, b]) = tint {
            squares["tint"] = json!([r, g, b, 1]);
        }
        let port = if tint.is_some() { "object" } else { "mesh" };
        let scene = Scene::default()
            .node("render", "render", json!({}))
            .seen_from(camera)
            .lit(json!({"fill":1}))
            .node("squares", "squares", squares)
            .cable(&format!("squares:{port}"), "render:object0");
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        let image = bytes(plan.read_buffer("render", "image", None).unwrap());
        let depth = floats(
            plan.read_buffer("render", "depthMap", Some("r32f"))
                .unwrap(),
        );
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
    let at = [400., 400., 400., 400., 500.];
    assert!(look(4, None).into_iter().eq(expected.into_iter().zip(at)));
    let less: Vec<_> = look(4, Some([0.5, 1., 1.])).iter().map(|n| n.0).collect();
    let near = |(a, b): (&u8, u8)| a.abs_diff(b) <= 1;
    assert!(less[1].iter().zip([87, 89, 179]).all(near), "{less:?}");
    assert_eq!([less[2], less[4]], [expected[2], expected[4]]);
    let plain = look(3, None);
    assert_eq!(plain[..4], look(4, None)[..4]);
    assert_eq!(plain[4], ([255; 3], 400.));
    assert!(look(1, None).iter().all(|&n| n == ([214, 214, 209], 400.)));
}

#[tokio::test]
async fn a_shadow_stays_as_fine_with_more_lamps() {
    let Some(mut engine) = library().await else {
        return;
    };
    let mut seen = |dark: usize| {
        let light = json!({"size":3,"lamp":[120, 300, 200],"detail":0.5,"dark":dark});
        let camera = json!({"position":[310, 260, 530],"frame":[96, 54]});
        shoot(&mut engine, &Scene::new(camera, light, &things()))
    };
    let [one, four] = [0, 3].map(&mut seen);
    assert!(same_colors(&one, &four));
}

#[tokio::test]
async fn a_faint_copy_lets_through_what_is_behind_it() {
    let Some(mut engine) = library().await else {
        return;
    };
    let camera = json!({"projection":"Orthographic","orthoHeight":100,"position":[0, 0, 500],"target":[0, 0, 0],"frame":[9, 9]});
    let mut center = |count: usize, opacity: f64| {
        let places =
            (0..count).map(|z| json!({"position":[0, 0, z],"color":[1, 1, 1],"opacity":opacity}));
        let scene = Scene::default()
            .node("render", "render", json!({}))
            .seen_from(camera.clone())
            .lit(json!({"fill":1}))
            .node("mesh", "mesh", json!({"divisions":1}))
            .node(
                "copy",
                "copies",
                json!({"places":places.collect::<Vec<_>>()}),
            )
            .cable("mesh:mesh", "copy:original")
            .cable("copy:copies", "render:object0");
        let mut plan = engine.compile(&scene.graph()).unwrap();
        plan.run().unwrap();
        bytes(plan.read_buffer("render", "image", None).unwrap())[4 * 40..4 * 41].to_vec()
    };
    assert_eq!(center(1, 1.), [255; 4]);
    assert_eq!(center(1, 0.4), [255, 255, 255, 102]);
    assert_eq!(center(1, 0.), [0; 4]);
    assert!(center(100, 0.05)[3] > 250);
}

#[tokio::test]
async fn a_shadow_is_as_dark_as_its_object_is_opaque() {
    let Some(mut engine) = library().await else {
        return;
    };
    let mut lit = |opacities: &[f64]| {
        let camera = json!({"position":[0,900,0],"target":[0,0,-1],"projection":"Orthographic","orthoHeight":20,"frame":[9, 9]});
        let floor = thing(
            json!({"shape":"Plane","width":4000,"height":4000,"divisions":1}),
            json!({"rotation":[-90,0,0]}),
            [1.; 3],
        );
        let places: Vec<_> = (1..)
            .zip(opacities)
            .map(|(k, opacity)| json!({"position":[120 * k, 100 * k, 0],"color":[1, 1, 1],"opacity":opacity}))
            .collect();
        let scene = Scene::new(camera, json!({"size":3,"lamp":[600,500,0]}), &[floor])
            .node(
                "box",
                "mesh",
                json!({"width":60,"height":60,"depth":60,"divisions":1}),
            )
            .node("copy", "copies", json!({"places":places}))
            .cable("box:mesh", "copy:original")
            .cable("copy:copies", "render:object1");
        shoot(&mut engine, &scene).light[4 * 40]
    };
    let [open, shut, faint] = [&[0.][..], &[1.], &[0.5, 0.2]].map(&mut lit);
    let through = (faint - shut) / (open - shut);
    assert!((through - 0.4).abs() < 0.01, "{through}");
}

struct Desk(LiveGraph);

impl Desk {
    async fn new(scene: &Scene) -> Option<Self> {
        Some(Self(library().await?.live(&scene.graph()).unwrap()))
    }

    fn show(&mut self, scene: &Scene, id: &str) -> (BTreeMap<String, Values>, Value) {
        let graph = scene.graph();
        let all: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        self.0.update(&graph).unwrap();
        self.0.refresh_at(&all, Duration::ZERO).unwrap();
        let card = look(&mut self.0, &[id.into()], None).displays[id].clone();
        assert_eq!(card["error"], Value::Null, "{card}");
        (self.0.results().clone(), card["widgets"].clone())
    }
}

fn says(card: &Value, words: &str) -> bool {
    match card {
        Value::Object(entries) => {
            let text = entries.get("text").and_then(Value::as_str);
            text.is_some_and(|text| text.starts_with(words))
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
        .node("gaps", "gaps", json!({}))
        .cable("mesh0:mesh", "gaps:mesh");
    let Some(mut desk) = Desk::new(&whole).await else {
        return;
    };
    let mut look = |scene: &Scene, drawn: bool| {
        let (results, card) = desk.show(scene, "render");
        let empty = Values::new();
        let render = results.get("render").unwrap_or(&empty);
        let missing = ["image", "depthMap"].map(|port| render.get(port).is_none_or(Value::is_null));
        assert_eq!(missing, [!drawn; 2], "{render:?}");
        assert!(drawn || says(&card, "—"), "{card}");
    };
    look(&whole, true);
    for (from, port) in [
        ("camera", "camera"),
        ("mesh", "object0"),
        ("light", "light0"),
    ] {
        let hole = whole
            .clone()
            .cable(&format!("none:{from}"), &format!("render:{port}"));
        look(&hole, false);
        look(&whole, true);
    }
    look(&whole.clone().cable("gaps:meshes", "render:object0"), true);
    look(&whole.clone().without("render:camera"), true);
    let unlit = whole.clone().without("render:light0");
    look(&unlit.clone().opened("render", "light0"), true);
    look(&unlit.cable("none:light", "render:light1"), false);
    look(&whole.clone().cable("none:light", "render:light1"), true);
    look(&whole.clone().without("render:object0"), false);
}

#[tokio::test]
async fn extreme_inputs_give_an_empty_picture_or_a_right_one() {
    let Some(mut engine) = library().await else {
        return;
    };
    let mut covered = |name: &str, camera: Value, mesh: Value, place: Value| {
        let mut camera = camera;
        camera["frame"] = json!([64, 36]);
        let scene = Scene::new(camera, json!({}), &[thing(mesh, place, [1., 0.5, 0.2])]);
        let shot = shoot(&mut engine, &scene);
        let far = shot.world.clip[1];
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
    let cube = json!({"width":200,"height":200,"depth":200,"divisions":1});
    let none = json!({});
    let whole = covered("plain", none.clone(), cube.clone(), none.clone());
    assert!(whole > 100);
    let scale = |n: f64| json!({"scale":[n, n, n]});
    for (name, camera, place) in [
        (
            "behind the camera",
            none.clone(),
            json!({"position":[1000,800,1400]}),
        ),
        (
            "beyond the far plane",
            json!({"clipping":[10,500]}),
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
        ("no limit", json!({"clipping":[1e-300,1e39]}), none.clone()),
        (
            "a long way off",
            json!({"position":[1e9 + 500.,400,700],"target":[1e9,0,0]}),
            json!({"position":[1e9,0,0]}),
        ),
    ] {
        assert_eq!(covered(name, camera, cube.clone(), place), whole, "{name}");
    }
    for (name, mesh, place) in [
        ("a flat transform", cube.clone(), json!({"scale":[1,0,1]})),
        (
            "a flat mesh",
            json!({"width":0,"height":200,"depth":200,"divisions":1}),
            none.clone(),
        ),
    ] {
        let count = covered(name, none.clone(), mesh, place);
        assert!(count > 30 && count < whole, "{name}: {count}");
    }
    let sheet = json!({"shape":"Plane","width":5000,"height":4000});
    let edge = covered("edge", json!({"position":[900,0,0]}), sheet, none.clone());
    assert_eq!(edge, 0);
    let camera = json!({"position":[0,0,100],"target":[30,10,0]});
    let inside = covered("eye on a face", camera, cube, none);
    assert_eq!(inside, 64 * 36);
}

#[tokio::test]
async fn every_size_fits_the_frame_of_its_camera() {
    let Some(mut engine) = library().await else {
        return;
    };
    let things = [thing(
        json!({"width":200,"height":200,"depth":200,"divisions":1}),
        json!({}),
        [1., 0.5, 0.2],
    )];
    for (frame, [width, height]) in [
        ([1.5, 1.], [2, 1]),
        ([333., 1000.], [333, 1000]),
        ([192., 108.], [192, 108]),
        ([81.4, 44.6], [82, 45]),
        ([1., 1.], [1, 1]),
        ([0.1, 0.4], [1, 4]),
        ([4096., 3.], [4096, 3]),
    ] {
        let scene = Scene::new(json!({"frame":frame}), json!({}), &things)
            .node(
                "pins",
                "stands",
                json!({"stands":[[[0, 0, 100], 0], [[0, 0, -100], 0]]}),
            )
            .node("project", "project", json!({}))
            .cable("camera:camera", "project:camera")
            .cable("pins:positions", "project:points")
            .cable("render:depthMap", "project:depthMap");
        let shot = shoot(&mut engine, &scene);
        assert_eq!([shot.width, shot.height], [width, height], "{frame:?}");
        if width * height < 6000 {
            compare(&shot, &[things[0].color], &format!("{frame:?}"));
        }
        let visible = &shot.results["project"]["visible"];
        assert_eq!(visible[0], true, "{frame:?}");
        assert!(visible[1].is_boolean(), "{frame:?}");
        assert!(height < 45 || visible[1] == false, "{frame:?}");
    }
}

#[tokio::test]
async fn a_roughly_drawn_picture_keeps_the_size_of_its_camera() {
    let scene = Scene::new(json!({"frame":[64, 36]}), json!({}), &things());
    let Some(mut desk) = Desk::new(&scene).await else {
        return;
    };
    for detail in [0.5, 0.25, 0.01] {
        let mut scene = scene.clone();
        scene.nodes["render"]["settings"] = json!({"detail":detail});
        let (results, _) = desk.show(&scene, "render");
        for port in ["image", "depthMap", "objectMap"] {
            let made = &results["render"][port]["texture"];
            assert_eq!(
                [&made["width"], &made["height"]],
                [64, 36],
                "{detail} {port}"
            );
        }
    }
}

#[tokio::test]
async fn a_picture_with_too_long_a_side_is_refused_in_words() {
    let scene = |frame: [usize; 2]| Scene::new(json!({"frame":frame}), json!({}), &things());
    let Some(mut desk) = Desk::new(&scene([64, 36])).await else {
        return;
    };
    let mut error = |frame: [usize; 2]| {
        desk.0.update(&scene(frame).graph()).unwrap();
        let ids = ["render".to_string()];
        desk.0.refresh_at(&ids, Duration::ZERO).unwrap();
        desk.0.errors().get("render").cloned().unwrap_or_default()
    };
    assert_eq!(error([64, 36]), "");
    let found = error([32769, 4]);
    assert!(found.contains("pixels a side, not 32769 × 4"), "{found}");
    assert_eq!(error([64, 36]), "");
}

#[tokio::test]
async fn the_scene_holds_every_row_whatever_else_an_object_tells() {
    let Some(mut engine) = library().await else {
        return;
    };
    let sparks = "export default { outputs: { dots: points({ position: vector(3), id: number(), age: number() }) },
        execute: () => ({ dots: createPoints({ position: vector(3), id: number(), age: number() }, { position: [0, 0, 0, 9, 0, 0], id: [4, 7], age: [1, 2] }) }) }";
    let part = "const corner = { position: vector(3), normal: vector(3) };
        export default { outputs: { parts: array(struct({ name: string(), geometry: mesh(corner) })) },
        execute: () => ({ parts: [{ name: 'Wall', geometry: createMesh(corner, { position: [0, 0, 0, 9, 0, 0, 0, 9, 0], normal: [0, 0, 1, 0, 0, 1, 0, 0, 1] }) }] }) }";
    engine.register("sparks", sparks).await.unwrap();
    engine.register("part", part).await.unwrap();
    let scene = Scene::new(json!({"frame":[64, 36]}), json!({}), &things())
        .node("sparks", "sparks", json!({}))
        .node("part", "part", json!({}))
        .cable("sparks:dots", "render:object1")
        .cable("part:parts", "render:object2");
    let results = engine.compile(&scene.graph()).unwrap().run().unwrap();
    let objects = results["render"]["scene"]["objects"].as_array().unwrap();
    assert_eq!(objects.len(), things().len() + 2);
    let dots = objects[things().len()]["geometry"]["points"].as_object();
    assert_eq!(dots.unwrap().keys().collect::<Vec<_>>(), ["position", "id"]);
    let wall = objects[things().len() + 1].as_object().unwrap();
    assert_eq!(wall.keys().collect::<Vec<_>>(), ["geometry"]);
}

#[tokio::test]
async fn an_error_names_the_row_and_the_place_in_its_list() {
    let lines = json!({"points":[[0, 0, 0], [0, 100, 0]],"links":[[0, 1]]});
    let scene = Scene::new(json!({"frame":[64, 36]}), json!({}), &things())
        .node("strings", "strings", lines)
        .node("pictured", "pictured", json!({}))
        .cable("strings:lines", "pictured:lines");
    let Some(mut desk) = Desk::new(&scene).await else {
        return;
    };
    for (port, name) in [
        ("object0", "Item 1 of Object"),
        ("object1", "Item 1 of Object 2"),
    ] {
        let scene = scene
            .clone()
            .cable("pictured:objects", &format!("render:{port}"));
        desk.0.update(&scene.graph()).unwrap();
        desk.0
            .refresh_at(&["render".into()], Duration::ZERO)
            .unwrap();
        let found = desk.0.errors()["render"].clone();
        assert!(found.contains(&format!("{name} is lines")), "{found}");
    }
}

#[tokio::test]
async fn a_picture_that_is_not_there_yet_gives_no_light_from_all_around() {
    let mut engine = Engine::new().unwrap();
    let kind = "ambient-light";
    engine.register(kind, library_node(kind)).await.unwrap();
    let nothing = "export default { outputs: { image: texture() }, execute: () => null }";
    engine.register("nothing", nothing).await.unwrap();
    let scene = Scene::default().node("light", kind, json!({}));
    let mut lit = |scene: &Scene| {
        let results = engine.compile(&scene.graph()).unwrap().run().unwrap();
        !results["light"]["light"].is_null()
    };
    assert!(lit(&scene));
    assert!(!lit(&scene
        .node("none", "nothing", json!({}))
        .cable("none:image", "light:image")));
}

#[tokio::test]
async fn an_empty_pixel_is_no_wall_to_project() {
    let scene = |far: f64| {
        Scene::default()
            .node("render", "render", json!({}))
            .seen_from(json!({"frame":[64, 36],"clipping":[10, far]}))
            .node("none", "empty", json!({}))
            .cable("none:meshes", "render:object0")
            .node("pin", "stands", json!({"stands":[[[0, 0, 0], 0]]}))
            .node("project", "project", json!({}))
            .cable("camera:camera", "project:camera")
            .cable("pin:positions", "project:points")
            .cable("render:depthMap", "project:depthMap")
    };
    let Some(mut desk) = Desk::new(&scene(100_000.)).await else {
        return;
    };
    for far in [100_000., 100_000.1] {
        let (results, _) = desk.show(&scene(far), "project");
        assert_eq!(results["project"]["visible"], json!([true]), "{far}");
    }
}

#[tokio::test]
async fn cards_keep_their_controls_and_tell_the_cause_when_the_gpu_refuses_a_program() {
    let Some(mut engine) = editor().await else {
        return;
    };
    let shader = "import { shaderShape } from 'ROOT/libraries/scene/shapes.ts';
        export default { settings: { source: setting(string(), '') }, outputs: { shader: shaderShape },
            execute: ({ config: { source } }) => ({ shader: { source, numbers: [0, 0, 0, 0], images: [], lists: [] } }) };";
    let shader = shader.replace("ROOT", ROOT);
    engine.register("shader", shader).await.unwrap();
    let ids = ["render".to_owned()];
    let graph = |shade: &str| {
        Scene::new(json!({"frame":[32, 24]}), json!({}), &things()[..1])
            .node("shader", "shader", json!({"source":shade}))
            .cable("shader:shader", "render:surfaceShader")
            .graph()
    };
    let fine = "fn shade(s: Surface) -> vec3f { return s.lit; }";
    let broken = "const glow = 1.0;\nfn shade(s: Surface) -> vec3f { return s.lit * glow + glov; }";
    let mut live = engine.live(&graph(fine)).unwrap();
    let mut presenter = gemma::Presenter::default();
    for (shade, cause) in [(fine, ""), (broken, "unresolved value 'glov'"), (fine, "")] {
        live.update(&graph(shade)).unwrap();
        let card = until(|| {
            live.refresh_at(&ids, Duration::ZERO).unwrap();
            let mut frame = live.prepare_preview(&ids, None, false, None)(&mut presenter).unwrap();
            let card = frame.displays.remove("render").unwrap();
            let reason = card["media_error"].as_str().unwrap_or_default();
            if reason.is_empty() == cause.is_empty() {
                Ok(card)
            } else {
                Err(card)
            }
        });
        assert_eq!(card["error"], Value::Null, "{card}");
        assert!(card["widgets"].to_string().contains("\"size\""), "{card}");
        let reason = card["media_error"].as_str().unwrap_or_default();
        assert!(reason.contains(cause), "{reason}");
        let shown = says(&card["widgets"], "WGSL: unresolved value");
        assert_eq!(shown, !cause.is_empty(), "{card}");
    }
}

#[tokio::test]
async fn a_particle_keeps_its_speed_and_its_id_while_others_die() {
    if !graphics() {
        return;
    }
    let mut engine = Engine::new().unwrap();
    let source = library_node("particles");
    engine.register("particles", source).await.unwrap();
    let config =
        json!({"rate": 300, "duration": 0.5, "velocity": [1, 0, 0], "spread": 0, "variation": 0.5});
    let nodes = json!({"particles":{"kind":"particles","settings":config}});
    let mut live = engine.live(&wired(nodes, [])).unwrap();
    let mut ticks: Vec<BTreeMap<u64, f64>> = vec![];
    for _ in 0..60 {
        live.step().unwrap();
        live.refresh(&["particles".into()]).unwrap();
        let places = json!(live.results()["particles"]["places"]);
        let ids = places.as_array().unwrap().iter();
        let found: Vec<_> = ids
            .map(|place| {
                let x = place["position"][0].as_f64().unwrap();
                (place["id"].as_u64().unwrap(), x)
            })
            .collect();
        assert!(found.is_sorted_by(|a, b| a.0 < b.0));
        ticks.push(found.into_iter().collect());
    }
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
