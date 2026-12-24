use gemma::{Graph, LiveGraph, MediaBuffer, Project};
use serde_json::{Value, json};
use std::{fs, time::Duration};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

struct Lab {
    folder: tempfile::TempDir,
    graph: LiveGraph,
}

impl Lab {
    fn new(kinds: &[(&str, String)], graph: Value) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let empty = serde_json::from_value(json!({"nodes": []})).unwrap();
        let mut engine = Project::open(ROOT).unwrap().engine(&empty).unwrap();
        let place = json!(folder.path());
        let standin = json!(format!("{ROOT}/tests/fixtures/matte.js"));
        for (kind, source) in kinds {
            let source = format!(
                "{source}
                for (const name of ['XDG_CACHE_HOME', 'LOCALAPPDATA', 'HOME']) process.env[name] = {place};
                process.env.GEMMA_MATTE = {standin};"
            );
            engine.register_at(kind, &source, None).unwrap();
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
            export default {{
                outputs: {{ found: string() }},
                async execute() {{ return {{ found: JSON.stringify(await {name}()) }}; }},
            }};"
        );
        let nodes = json!({"simulation_hz": 1000, "nodes": [{"id": "check", "kind": "check"}]});
        let lab = Self::new(&[("check", source)], nodes);
        let found = lab.graph.results()["check"]["found"].clone();
        serde_json::from_str(found.as_str().unwrap()).unwrap()
    }

    fn bytes(&mut self, port: &str) -> Vec<u8> {
        match self.graph.read_buffer("cut", port, None).unwrap() {
            MediaBuffer::Bytes(bytes) => bytes.to_vec(),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_subject_stays_and_the_rest_turns_clear() {
    let photo = "export default {
        outputs: { image: texture() },
        execute() {
            const pixel = (x, y) => [
                ...y < 10 || y >= 30 || x < 19 || x >= 40 ? [100, 100, 100] : x === 19 ? [160, 105, 105] : [220, 0, 0],
                x >= 20 && y < 14 ? 100 : 255,
            ];
            const data = Array.from({ length: 2400 }, (_, i) => pixel(i % 60, Math.floor(i / 60)));
            return { image: createTexture({ width: 60, height: 40 }, Uint8Array.from(data.flat())) };
        },
    };";
    let cut = format!(
        "import node from '{ROOT}/libraries/graphics/remove-background.js';
        export default node;"
    );
    let mut lab = Lab::new(
        &[("photo", photo.into()), ("cut", cut)],
        json!({
            "simulation_hz": 1000,
            "nodes": [{"id": "photo", "kind": "photo"}, {"id": "cut", "kind": "cut"}],
            "connections": [{"from": {"node": "photo", "port": "image"}, "to": {"node": "cut", "port": "image"}}],
        }),
    );
    let (image, mask) = (lab.bytes("image"), lab.bytes("mask"));
    let pixel = |x: usize, y: usize| &image[4 * (60 * y + x)..][..4];
    assert_eq!(pixel(5, 5), [0, 0, 0, 0]);
    assert_eq!(pixel(30, 20), [220, 0, 0, 255]);
    assert!(pixel(30, 12)[0] > 215 && (80..=100).contains(&pixel(30, 12)[3]));
    let mixed = pixel(19, 20);
    assert!(mixed[0] > 200 && mixed[1] < 50 && (100..160).contains(&mixed[3]));
    assert!((0..2400).all(|i| image[4 * i + 3] == mask[i]));
    let status = lab.folder.path().join("gemma/matte/status");
    assert_eq!(fs::read_dir(status).unwrap().count(), 0);
}

#[test]
fn a_download_survives_what_a_network_does() {
    let unplugged = "The connection failed. The models have to be downloaded once. Check the network and try again";
    let twice = "The download of model arrived damaged twice. Try again later";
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
            "swept": ["model.safetensors", "new"],
        })
    );
}
