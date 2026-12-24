mod common;
use common::library_node;
use gemma::{Engine, Graph, MediaBuffer, Presenter};
use serde_json::{Value, json};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

const FLAT: &str = "
    import { pass } from 'ROOT/libraries/graphics/pass.js';
    export default {
        config: { color: [0, 0, 0, 1], size: [4, 2] }, outputs: { image: texture() },
        execute: ({ config: { color, size: [width, height] } }) => ({ image: pass({ width, height,
            settings: { color }, code: 'fn draw(at: vec2f) -> vec4f { return settings.color; }' }) }),
    };";
const SUM: &str = "
    import { pass } from 'ROOT/libraries/graphics/pass.js';
    export default {
        inputs: { a: texture(), b: texture() }, outputs: { image: texture() },
        execute({ inputs: { a, b } }) {
            const { width, height } = (a ?? b).texture;
            return { image: pass({ width, height, images: [a, b], code: `fn draw(at: vec2f) -> vec4f {
                return textureLoad(image0, vec2i(at), 0) + textureLoad(image1, vec2i(at), 0); }` }) };
        },
    };";
const SCALE: &str = "
    import { pass } from 'ROOT/libraries/graphics/pass.js';
    export default {
        config: { factor: 1 }, inputs: { image: texture() }, outputs: { image: texture() },
        execute({ config: { factor }, inputs: { image } }) {
            const { width, height } = image.texture;
            return { image: pass({ width, height, images: [image], settings: { factor }, code: `fn draw(at: vec2f) -> vec4f {
                let c = textureSampleLevel(image0, smoothly, at / vec2f(textureDimensions(image0)), 0.0);
                return vec4f(c.rgb * settings.factor, c.a); }` }) };
        },
    };";
const GRAY: &str = "
    export default {
        config: { format: 'r8', level: 0 }, outputs: { image: texture() },
        execute: ({ config: { format, level } }) => ({
            image: createTexture({ width: 4, height: 2, format }, Array(format === 'rgba16f' ? 32 : 8).fill(level)),
        }),
    };";
const LEVELS: &str = "export default {
    outputs: { image: texture() },
    execute: () => ({ image: createTexture({ width: 256, height: 1 }, Uint8Array.from({ length: 1024 }, (_, i) => i % 4 < 3 ? i >> 2 : 255)) }),
};";
const ANSWERS: &str = "export default {
    outputs: { text: string() },
    execute() {
        const { card } = globalThis[Symbol.for('gemma.media')];
        const note = new Uint8Array(new SharedArrayBuffer(16));
        new TextEncoder().encodeInto('torn', note);
        const told = [1, -4, -1, -3, 0].map(status => {
            const cells = new Int32Array(new SharedArrayBuffer(16));
            cells[0] = status;
            try { return card.answer({ cells, note }); } catch ({ message, passing }) { return passing ?? message; }
        });
        return { text: told.join() };
    },
};";
const TRAIL: &str = "
    import { budget, pass } from 'ROOT/libraries/graphics/pass.js';
    budget.card = 16 * 1024 * 1024;
    export default {
        stateful: true, outputs: { image: texture(), taken: number() },
        execute({ previous }) {
            const image = pass({ width: 256, height: 256, images: [previous?.outputs.image ?? null],
                code: `fn draw(at: vec2f) -> vec4f { return textureLoad(image0, vec2i(at), 0) + vec4f(1.0 / 255.0, 0.0, 0.0, 1.0); }` });
            return { image, taken: Math.max(budget.taken, previous?.outputs.taken ?? 0) };
        },
    };";
const STAGE: &str = "
    import { array, transforms } from '@gemma/core';
    import { objectShape } from 'ROOT/libraries/scene/shapes.js';
    import { cameraShape, createCamera } from 'ROOT/libraries/scene/view.js';
    const camera = createCamera({ eye: [0, 0, 5], target: [0, 0, 0], up: [0, 1, 0], frame: [8, 1], clip: [1, 9], lens: 'Orthographic', height: 1 });
    let geometry;
    const map = data => createTexture({ width: 8, height: 1, format: 'r32f' }, data);
    export default {
        stateful: true, outputs: { camera: cameraShape, mesh: array(objectShape), depth: texture(), ids: texture() },
        execute({ tick }) {
            geometry ??= createMesh({ position: vector(3), normal: vector(3) }, { position: Array(9).fill(0), normal: Array(9).fill(0) });
            const thing = x => ({ geometry, placement: transforms.from({ position: [x, 0, 0] }) });
            return { camera, mesh: [thing(tick), thing(0)],
                depth: map([5, 5, 5, 5, 5, 5, 5, 4 + tick % 2]), ids: map([1, 1, 1, 0, 2, 2, 2, 2]) };
        },
    };";
const VIEW: &str = "export default {
    inputs: { image: texture() },
    display: ({ ports: { image } }) => [ui.field(gp.text(glance(image.value)?.data.slice(0, 4).join() ?? 'on its way'))],
};";
const READER: &str = "export default {
    inputs: { image: texture() }, outputs: { text: string() },
    async execute({ inputs: { image } }) { return { text: readBuffer(image).slice(0, 4).join() }; },
};";
const TORN: &str = "
    import { pass } from 'ROOT/libraries/graphics/pass.js';
    export default {
        outputs: { image: texture() },
        execute: () => ({ image: pass({ width: 4, height: 2, code: 'fn draw(at: vec2f) -> vec4f { return torn; }' }) }),
    };";
const EMPTY: &str =
    "export default { outputs: { image: texture() }, execute: () => ({ image: null }) };";

const LINE: &str = "
    import { blur } from 'ROOT/libraries/graphics/blur.js';
    export default {
        outputs: { radii: array(number()) },
        execute() {
            const width = 601, height = 32, middle = 300;
            const line = createTexture({ width, height }, Uint8Array.from({ length: 4 * width * height }, (_, i) => (i >> 2) % width === middle ? 255 : 0));
            const radii = [2, 6, 40, 130].map(radius => {
                const soft = readBuffer(blur(line, [radius, radius]), 'rgba16f');
                let sum = 0, spread = 0;
                for (let x = 0; x < width; x++) {
                    sum += soft[4 * x + 3];
                    spread += soft[4 * x + 3] * (x - middle) ** 2;
                }
                return 2 * Math.sqrt(spread / sum);
            });
            return { radii };
        },
    };";

async fn library() -> Option<Engine> {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("flat", FLAT),
        ("sum", SUM),
        ("scale", SCALE),
        ("gray", GRAY),
        ("levels", LEVELS),
        ("trail", TRAIL),
        ("view", VIEW),
        ("reader", READER),
        ("torn", TORN),
        ("stage", STAGE),
        ("empty", EMPTY),
    ] {
        let source = source.replace("ROOT", env!("CARGO_MANIFEST_DIR"));
        engine.register(kind, source).await.unwrap();
    }
    for kind in [
        "delay",
        "motion-map",
        "place-image",
        "resize",
        "time-map",
        "warp",
    ] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let probe = graph(json!([{"id": "flat", "kind": "flat"}]), &[]);
    let mut plan = engine.compile(&probe).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("flat", "image", None);
    drop(plan);
    match image {
        Ok(_) => Some(engine),
        Err(error) => {
            let error = error.to_string();
            assert!(error.contains("needs WebGPU"), "{error}");
            eprintln!("NOT CHECKED: there is no WebGPU adapter");
            None
        }
    }
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    let end = |text: &str| {
        let (node, port) = text.split_once(':').unwrap();
        json!({"node": node, "port": port})
    };
    let connections: Vec<_> = wires
        .iter()
        .map(|(from, to)| json!({"from": end(from), "to": end(to)}))
        .collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": connections})).unwrap()
}

fn first(buffer: MediaBuffer) -> [u8; 4] {
    let MediaBuffer::Bytes(bytes) = buffer else {
        panic!("expected bytes")
    };
    bytes[..4].try_into().unwrap()
}

fn covered(picture: MediaBuffer, width: usize) -> Vec<String> {
    let MediaBuffer::Bytes(bytes) = picture else {
        panic!("expected bytes")
    };
    let mark = |c: &[u8]| if c[3] == 255 { '#' } else { '.' };
    let rows = bytes.chunks(4 * width);
    rows.map(|row| row.chunks(4).map(mark).collect()).collect()
}

#[tokio::test]
async fn a_pass_reads_an_empty_picture_as_transparent() {
    let Some(mut engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.0331, 0.1329, 0.3185, 1]}},
        {"id": "empty", "kind": "empty"}, {"id": "sum", "kind": "sum"},
    ]);
    let g = graph(nodes, &[("empty:image", "sum:a"), ("flat:image", "sum:b")]);
    let mut plan = engine.compile(&g).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("sum", "image", None).unwrap();
    assert_eq!(first(image), [51, 102, 153, 255]);
}

#[tokio::test]
async fn a_pass_reads_and_writes_light_whatever_its_picture_holds() {
    let Some(mut engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.0331, 0.1329, 0.3185, 1]}},
        {"id": "dim", "kind": "scale", "config": {"factor": 0.002}},
        {"id": "lit", "kind": "scale", "config": {"factor": 1000}},
        {"id": "mask", "kind": "gray", "config": {"level": 51}},
        {"id": "half", "kind": "scale", "config": {"factor": 2}},
        {"id": "depth", "kind": "gray", "config": {"format": "r32f", "level": 4000}},
        {"id": "near", "kind": "scale", "config": {"factor": 0.0001}},
        {"id": "own", "kind": "gray", "config": {"format": "rgba16f", "level": 1}},
        {"id": "low", "kind": "scale", "config": {"factor": 0.2}},
        {"id": "levels", "kind": "levels"}, {"id": "same", "kind": "scale"},
    ]);
    let wires = [
        ("flat:image", "dim:image"),
        ("dim:image", "lit:image"),
        ("mask:image", "half:image"),
        ("depth:image", "near:image"),
        ("own:image", "low:image"),
        ("levels:image", "same:image"),
    ];
    let mut plan = engine.compile(&graph(nodes, &wires)).unwrap();
    plan.run().unwrap();
    let mut read = |node| first(plan.read_buffer(node, "image", None).unwrap());
    let mut check = |node, expected: [u8; 4]| {
        let found = read(node);
        let near = found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) < 2);
        assert!(near, "{node}: {found:?}, not {expected:?}");
    };
    check("lit", [73, 141, 209, 255]);
    check("half", [170, 170, 170, 255]);
    check("near", [170, 170, 170, 255]);
    check("low", [124, 124, 124, 255]);
    let mut whole = |node| plan.read_buffer(node, "image", None).unwrap();
    assert_eq!(whole("same"), whole("levels"));
}

#[tokio::test]
async fn a_blur_is_as_wide_as_its_radius_however_small_its_copies() {
    let Some(mut engine) = library().await else {
        return;
    };
    let source = LINE.replace("ROOT", env!("CARGO_MANIFEST_DIR"));
    engine.register("line", source).await.unwrap();
    let nodes = graph(json!([{"id": "line", "kind": "line"}]), &[]);
    let mut live = engine.live(&nodes).unwrap();
    live.step().unwrap();
    live.refresh(&["line".into()]).unwrap();
    let radii: Vec<f64> = serde_json::from_value(live.results()["line"]["radii"].clone()).unwrap();
    for (radius, wanted) in radii.iter().zip([2., 6., 40., 130.]) {
        assert!((radius / wanted - 1.).abs() < 0.01, "{radii:?}");
    }
}

#[tokio::test]
async fn a_resized_picture_lies_where_it_is_aligned() {
    let Some(mut engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [1, 0, 0, 1]}},
        {"id": "whole", "kind": "resize", "config": {"size": [8, 8], "align": [0, 1]}},
        {"id": "fill", "kind": "resize", "config": {"size": [3, 3], "fit": "fill"}},
        {"id": "keep", "kind": "resize", "config": {"size": [6, 4], "fit": "keep", "align": [1, -1]}},
    ]);
    let ends = ["whole:image", "fill:image", "keep:image"].map(|end| ("flat:image", end));
    let mut plan = engine.compile(&graph(nodes, &ends)).unwrap();
    plan.run().unwrap();
    let mut covered = |node, width| covered(plan.read_buffer(node, "image", None).unwrap(), width);
    assert_eq!(
        covered("whole", 8),
        [["########"; 4], ["........"; 4]].concat()
    );
    assert_eq!(covered("fill", 3), ["###"; 3]);
    assert_eq!(covered("keep", 6), ["......", "......", "..####", "..####"]);
}

#[tokio::test]
async fn placed_and_warped_pictures_move_like_drawings() {
    let Some(mut engine) = library().await else {
        return;
    };
    let placed = |x: [f64; 2], y: [f64; 2], origin: [f64; 2]| json!({"transform": {"x": x, "y": y, "origin": origin}});
    let warp = json!({"amount": [2, 1], "outside": "clear"});
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [1, 0, 0, 1], "size": [6, 4]}},
        {"id": "white", "kind": "flat", "config": {"color": [1, 1, 1, 1]}},
        {"id": "clear", "kind": "flat", "config": {"color": [0, 0, 0, 0]}},
        {"id": "moved", "kind": "place-image", "config": placed([1., 0.], [0., 1.], [2., 1.])},
        {"id": "turned", "kind": "place-image", "config": placed([0., 1.], [-1., 0.], [1., 0.])},
        {"id": "pushed", "kind": "warp", "config": warp},
        {"id": "still", "kind": "warp", "config": warp},
    ]);
    let mut ends = ["moved:image", "turned:image", "pushed:image", "still:image"]
        .map(|end| ("flat:image", end))
        .to_vec();
    ends.extend([("white:image", "pushed:map"), ("clear:image", "still:map")]);
    let mut plan = engine.compile(&graph(nodes, &ends)).unwrap();
    plan.run().unwrap();
    let mut covered = |node| covered(plan.read_buffer(node, "image", None).unwrap(), 6);
    assert_eq!(covered("moved"), ["..####", "..####", "..####", "......"]);
    assert_eq!(covered("turned"), ["..####"; 4]);
    assert_eq!(covered("pushed"), covered("moved"));
    assert_eq!(covered("still"), ["######"; 4]);
}

#[tokio::test]
async fn an_answer_of_the_card_says_whether_a_new_try_can_help() {
    let mut engine = Engine::new().unwrap();
    engine.register("answers", ANSWERS).await.unwrap();
    let nodes = graph(json!([{"id": "answers", "kind": "answers"}]), &[]);
    let mut live = engine.live(&nodes).unwrap();
    live.refresh(&["answers".into()]).unwrap();
    assert_eq!(
        live.results()["answers"]["text"],
        "true,false,torn,crowded,late"
    );
}

#[tokio::test]
async fn a_motion_map_follows_objects_and_leaves_out_what_was_hidden() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([{"id": "stage", "kind": "stage"}, {"id": "motion", "kind": "motion-map"}]);
    let ports = ["camera", "mesh", "depth", "ids"];
    let ends = ports.map(|port| (format!("stage:{port}"), format!("motion:{port}")));
    let mut live = engine
        .live(&graph(nodes, &ends.each_ref().map(|(a, b)| (&**a, &**b))))
        .unwrap();
    for _ in 0..3 {
        live.step().unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
    }
    live.refresh(&["motion".into()]).unwrap();
    let mut read = |port, format| live.read_buffer("motion", port, Some(format)).unwrap();
    let moved = [
        [0.; 2],
        [-1., 0.],
        [-1., 0.],
        [0.; 2],
        [0.; 2],
        [0.; 2],
        [0.; 2],
        [0.; 2],
    ];
    assert_eq!(read("motion", "rg32f"), MediaBuffer::F32(moved.concat()));
    let known = vec![0., 1., 1., 0., 1., 1., 1., 0.];
    assert_eq!(read("known", "r32f"), MediaBuffer::F32(known));
}

#[tokio::test]
async fn pictures_that_no_longer_fit_on_the_card_wait_in_main_memory() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "trail", "kind": "trail"}, {"id": "delay", "kind": "delay", "config": {"delay": 0.5}},
        {"id": "white", "kind": "flat", "config": {"color": [1, 1, 1, 1]}},
        {"id": "past", "kind": "time-map", "config": {"length": 0.5}},
    ]);
    let g = graph(
        nodes,
        &[
            ("trail:image", "delay:value"),
            ("trail:image", "past:image"),
            ("white:image", "past:map"),
        ],
    );
    let mut live = engine.live(&g).unwrap();
    for tick in 1..100 {
        live.step().unwrap();
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
    }
    let ids = ["trail", "delay", "past"].map(String::from);
    live.refresh(&ids).unwrap();
    let old = first(live.read_buffer("delay", "value", None).unwrap());
    let new = first(live.read_buffer("trail", "image", None).unwrap());
    let past = first(live.read_buffer("past", "image", None).unwrap());
    assert_eq!(past, old);
    assert_eq!((old, new), ([110, 0, 0, 255], [168, 0, 0, 255]));
    let taken = live.results()["trail"]["taken"].as_u64().unwrap();
    assert!((8 << 20..=16 << 20).contains(&taken), "{taken}");
}

#[tokio::test]
async fn a_card_goes_on_until_its_picture_has_arrived() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.0331, 0.1329, 0.3185, 1]}}, {"id": "view", "kind": "view"},
    ]);
    let mut live = engine
        .live(&graph(nodes, &[("flat:image", "view:image")]))
        .unwrap();
    live.step().unwrap();
    let mut presenter = Presenter::default();
    let begin = Instant::now();
    loop {
        let draw = live.prepare_frame(&["view".into()], None, false, None);
        let frame = draw(&mut presenter).unwrap();
        let card = frame.displays["view"].get();
        let expected = if frame.late {
            "on its way"
        } else {
            "51,102,153,255"
        };
        assert!(card.contains(expected), "{card}");
        if !frame.late {
            break;
        }
        assert!(begin.elapsed() < Duration::from_secs(20));
        sleep(Duration::from_millis(1));
    }
}

#[tokio::test]
async fn a_node_on_its_own_thread_waits_there_for_a_picture_of_the_card() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.0331, 0.1329, 0.3185, 1]}}, {"id": "good", "kind": "reader"},
        {"id": "torn", "kind": "torn"}, {"id": "bad", "kind": "reader"},
    ]);
    let wires = [("flat:image", "good:image"), ("torn:image", "bad:image")];
    let mut live = engine.live(&graph(nodes, &wires)).unwrap();
    live.step().unwrap();
    assert!(live.settle(Duration::from_secs(20)).unwrap());
    live.step().unwrap();
    live.refresh(&["good", "bad"].map(String::from)).unwrap();
    assert_eq!(live.results()["good"]["text"], "51,102,153,255");
    let errors = live.errors();
    assert!(
        !errors.contains_key("good") && errors["bad"].contains("torn"),
        "{errors:?}"
    );
}
