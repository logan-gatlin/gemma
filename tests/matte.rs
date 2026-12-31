use crate::common::node_file;
use crate::fixture::Fixture;
use gemma::{Graph, LiveGraph, MediaBuffer, Project};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("GEMMA_TEST_ROOT");

struct Lab {
    folder: tempfile::TempDir,
    graph: LiveGraph,
}

impl Lab {
    fn new(kinds: &[(&str, String)], graph: Value) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let empty = serde_json::from_value(json!({"nodes":{}})).unwrap();
        let mut engine = Project::open(ROOT).unwrap().engine(&empty).unwrap();
        let place = json!(folder.path());
        for (kind, source) in kinds {
            let source = format!(
                "{source}
                for (const name of ['XDG_CACHE_HOME', 'LOCALAPPDATA', 'HOME']) process.env[name] = {place};"
            );
            let signature = (*kind == "cut").then(|| crate::common::signature("remove-background"));
            if signature.is_some() {
                engine
                    .register_signed_at(kind, &source, None, signature)
                    .unwrap();
            } else {
                engine.fixture(kind, source).unwrap();
            }
        }
        let graph: Graph = serde_json::from_value(graph).unwrap();
        let ids: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        let mut graph = engine.live(&graph).unwrap();
        graph.step().unwrap();
        assert!(graph.settle(Duration::from_secs(30)).unwrap());
        let tick = graph.step().unwrap().tick.unwrap();
        graph.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        assert_eq!(graph.errors(), &Default::default());
        Self { folder, graph }
    }

    fn check(name: &str) -> Value {
        let source = format!(
            "import {{ {name} }} from '{ROOT}/tests/fixtures/matte-checks.js';
            export default class {{
                static test = 'out found:string';
                async execute() {{ return {{ found: JSON.stringify(await {name}()) }}; }}
            }};"
        );
        let nodes = json!({"ticks":1000,"nodes":{"check":{"kind":"check"}}});
        let lab = Self::new(&[("check", source)], nodes);
        let found = lab.graph.results()["check"]["found"].clone();
        serde_json::from_str(found.as_str().unwrap()).unwrap()
    }

    fn bytes(&mut self, port: &str, format: &str) -> Vec<u8> {
        match self.graph.read_buffer("cut", port, Some(format)).unwrap() {
            MediaBuffer::Bytes(bytes) => bytes.to_vec(),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_subject_stays_and_the_rest_turns_clear() {
    let photo = "export default class {
        static test = 'out image:texture';
        execute() {
            const pixel = (x, y) => [
                ...y < 10 || y >= 30 || x < 19 || x >= 40 ? [100, 100, 100] : x === 19 ? [160, 105, 105] : [220, 0, 0],
                x >= 20 && y < 14 ? 100 : 255,
            ];
            const data = Array.from({ length: 2400 }, (_, i) => pixel(i % 60, Math.floor(i / 60)));
            return { image: { width: 60, height: 40, data: Uint8Array.from(data.flat()) } };
        }
    };";
    let cut = format!(
        "import RemoveBackground from {:?}; import {{ models }} from '{ROOT}/tests/fixtures/matte-standin.ts'; export default class extends RemoveBackground {{ get models() {{ return models; }} }}",
        node_file("remove-background")
    );
    let mut lab = Lab::new(
        &[("photo", photo.into()), ("cut", cut)],
        json!({
            "ticks":1000,
            "nodes":{
                "photo":{"kind":"photo"},
                "cut":{"kind":"cut","inputs":{"image":"photo.image"}}
            }
        }),
    );
    let (image, mask) = (lab.bytes("image", "rgba8"), lab.bytes("mask", "r8"));
    let pixel = |x: usize, y: usize| &image[4 * (60 * y + x)..][..4];
    assert_eq!(pixel(5, 5), [0, 0, 0, 0]);
    assert_eq!(pixel(30, 20), [220, 0, 0, 255]);
    assert!(pixel(30, 12)[0] > 215 && (80..=100).contains(&pixel(30, 12)[3]));
    let mixed = pixel(19, 20);
    assert!(mixed[0] > 200 && mixed[1] < 50 && (100..160).contains(&mixed[3]));
    assert!((0..2400).all(|i| image[4 * i + 3] == mask[i]));
    assert!(!lab.folder.path().join("gemma").exists());
}

#[test]
fn a_download_survives_what_a_network_does() {
    let unplugged = "The connection failed. The models have to be downloaded once. Check the network and try again.";
    let twice = "The download of model arrived damaged twice. Try again later.";
    let done = |asked: Value| json!({"asked": asked, "left": ["model"], "same": true});
    let failed = |asked: u64, error: &str| json!({"asked": asked, "left": [], "error": error});
    assert_eq!(
        Lab::check("downloads"),
        json!({
            "plain": done(json!([null])),
            "cut": done(json!([null, "bytes=100000-"])),
            "silent": done(json!([null, "bytes=100000-"])),
            "restarted": done(json!([null, "bytes=100000-", null])),
            "repaired": done(json!([null, null])),
            "damaged": failed(2, twice),
            "long": failed(2, twice),
            "gone": failed(1, "The server no longer offers model (404)"),
            "busy": done(json!([null, null, null])),
            "offline": failed(0, unplugged),
        })
    );
}

#[test]
fn the_cache_stays_small_and_clean() {
    assert_eq!(
        Lab::check("results"),
        json!({
            "kept": 200, "same": true, "short": null, "damaged": null, "none": null,
            "swept": ["model.onnx", "model.onnx.part", "model.safetensors"],
        })
    );
}

#[test]
fn a_film_without_the_models_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let photo = "export default class {
        static test = 'out image:texture';
        execute() { return { image: { width: 1, height: 1, data: new Uint8Array(4) } }; }
    };";
    let cut = format!(
        "for (const name of ['XDG_CACHE_HOME', 'LOCALAPPDATA', 'HOME']) process.env[name] = {};
        export default (await import({:?})).default;",
        json!(folder.path()),
        node_file("remove-background")
    );
    let graph: Graph = serde_json::from_value(json!({"ticks":1000,"nodes":{
        "photo":{"kind":"photo"},
        "cut":{"kind":"cut","inputs":{"image":"photo.image"}}
    }}))
    .unwrap();
    let empty = serde_json::from_value(json!({"nodes":{}})).unwrap();
    let mut engine = Project::open(ROOT).unwrap().engine(&empty).unwrap();
    engine.fixture("photo", photo).unwrap();
    engine
        .register_signed_at(
            "cut",
            &cut,
            None,
            Some(crate::common::signature("remove-background")),
        )
        .unwrap();
    let mut film = engine.compile(&graph).unwrap();
    let frame = film.run_at(Duration::ZERO).unwrap();
    assert!(frame["cut"].is_empty());
    let warnings = film.warned();
    assert!(
        warnings
            .iter()
            .any(|(id, reason)| id == "cut" && reason.contains("Press Download on its card")),
        "{warnings:?}"
    );
}
