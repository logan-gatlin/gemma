mod common;
use common::library_node;
use gemma::{Engine, Graph, MediaBuffer};
use serde_json::{Value, json};

const FLAT: &str = "
    import { pass } from 'ROOT/libraries/scene/pass.js';
    export default {
        config: { color: [0, 0, 0, 1], size: [4, 2] }, outputs: { image: texture() },
        execute: ({ config: { color, size: [width, height] } }) => ({ image: pass({ width, height,
            settings: { color }, code: 'fn draw(at: vec2f) -> vec4f { return settings.color; }' }) }),
    };";
const SUM: &str = "
    import { pass } from 'ROOT/libraries/scene/pass.js';
    export default {
        inputs: { a: texture(), b: texture() }, outputs: { image: texture() },
        execute({ inputs: { a, b } }) {
            const { width, height } = (a ?? b).texture;
            return { image: pass({ width, height, images: [a, b], code: `fn draw(at: vec2f) -> vec4f {
                return textureLoad(image0, vec2i(at), 0) + textureLoad(image1, vec2i(at), 0); }` }) };
        },
    };";
const EMPTY: &str =
    "export default { outputs: { image: texture() }, execute: () => ({ image: null }) };";

async fn library() -> Option<Engine> {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [("flat", FLAT), ("sum", SUM), ("empty", EMPTY)] {
        let source = source.replace("ROOT", env!("CARGO_MANIFEST_DIR"));
        engine.register(kind, source).await.unwrap();
    }
    engine
        .register("delay", library_node("delay"))
        .await
        .unwrap();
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

#[tokio::test]
async fn a_pass_reads_an_empty_picture_as_transparent() {
    let Some(mut engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.2, 0.4, 0.6, 1]}},
        {"id": "empty", "kind": "empty"}, {"id": "sum", "kind": "sum"},
    ]);
    let g = graph(nodes, &[("empty:image", "sum:a"), ("flat:image", "sum:b")]);
    let mut plan = engine.compile(&g).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("sum", "image", None).unwrap();
    assert_eq!(first(image), [51, 102, 153, 255]);
}
