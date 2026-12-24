mod common;
use common::library_node;
use gemma::{Engine, Graph, MediaBuffer, Presenter};
use serde_json::{Value, json};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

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
const TRAIL: &str = "
    import { budget, pass } from 'ROOT/libraries/scene/pass.js';
    budget.card = 8 * 1024 * 1024;
    export default {
        stateful: true, outputs: { image: texture(), taken: number() },
        execute({ previous }) {
            const image = pass({ width: 256, height: 256, images: [previous?.outputs.image ?? null],
                code: `fn draw(at: vec2f) -> vec4f { return textureLoad(image0, vec2i(at), 0) + vec4f(1.0 / 255.0, 0.0, 0.0, 1.0); }` });
            return { image, taken: Math.max(budget.taken, previous?.outputs.taken ?? 0) };
        },
    };";
const VIEW: &str = "export default {
    inputs: { image: texture() },
    display: ({ ports: { image } }) => [ui.text(glance(image.value)?.data.slice(0, 4).join() ?? 'on its way')],
};";
const READER: &str = "export default {
    inputs: { image: texture() }, outputs: { text: string() },
    async execute({ inputs: { image } }) { return { text: readBuffer(image).slice(0, 4).join() }; },
};";
const TORN: &str = "
    import { pass } from 'ROOT/libraries/scene/pass.js';
    export default {
        outputs: { image: texture() },
        execute: () => ({ image: pass({ width: 4, height: 2, code: 'fn draw(at: vec2f) -> vec4f { return torn; }' }) }),
    };";
const EMPTY: &str =
    "export default { outputs: { image: texture() }, execute: () => ({ image: null }) };";

async fn library() -> Option<Engine> {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("flat", FLAT),
        ("sum", SUM),
        ("trail", TRAIL),
        ("view", VIEW),
        ("reader", READER),
        ("torn", TORN),
        ("empty", EMPTY),
    ] {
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

#[tokio::test]
async fn pictures_that_no_longer_fit_on_the_card_wait_in_main_memory() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "trail", "kind": "trail"}, {"id": "delay", "kind": "delay", "config": {"delay": 0.5}},
    ]);
    let g = graph(nodes, &[("trail:image", "delay:value")]);
    let mut live = engine.live(&g).unwrap();
    for tick in 1..100 {
        live.step().unwrap();
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
    }
    let ids = ["trail", "delay"].map(String::from);
    live.refresh(&ids).unwrap();
    let old = first(live.read_buffer("delay", "value", None).unwrap());
    let new = first(live.read_buffer("trail", "image", None).unwrap());
    assert_eq!((old, new), ([40, 0, 0, 255], [100, 0, 0, 255]));
    let taken = live.results()["trail"]["taken"].as_u64().unwrap();
    assert!((4 << 20..=8 << 20).contains(&taken), "{taken}");
}

#[tokio::test]
async fn a_card_goes_on_until_its_picture_has_arrived() {
    let Some(engine) = library().await else {
        return;
    };
    let nodes = json!([
        {"id": "flat", "kind": "flat", "config": {"color": [0.2, 0.4, 0.6, 1]}}, {"id": "view", "kind": "view"},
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
        {"id": "flat", "kind": "flat", "config": {"color": [0.2, 0.4, 0.6, 1]}}, {"id": "good", "kind": "reader"},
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
