use gemma::{Graph, LiveGraph, MediaBuffer, Presenter, Project};
use serde_json::{Value, json};
use std::time::Duration;

const WHITE: &str = r#"export default {
    outputs: { image: texture() },
    execute: () => ({ image: createTexture({ width: 40, height: 20 }, new Uint8Array(40 * 20 * 4).fill(255)) }),
}"#;

#[tokio::test]
async fn a_drawing_lies_over_a_background_and_cuts_a_mask() {
    let graph = |nodes: serde_json::Value| -> Graph { serde_json::from_value(nodes).unwrap() };
    let white = json!({"id":"white","kind":"white"});
    let mut whole = json!({
        "nodes": [
            {"id":"shape","kind":"@gemma/graphics#shape","config":{"shape":"rectangle","width":20,"height":10}},
            {"id":"red","kind":"@gemma/graphics#color","config":{"color":[1,0,0],"alpha":true,"opacity":0.5}},
            {"id":"paint","kind":"@gemma/graphics#paint","config":{"width":0}},
            {"id":"cel","kind":"@gemma/graphics#cel","config":{"width":40,"height":20}},
            {"id":"over","kind":"@gemma/graphics#composite"},
            {"id":"cut","kind":"@gemma/graphics#mask"}
        ],
        "connections": [
            {"from":{"node":"shape","port":"path"},"to":{"node":"paint","port":"path"}},
            {"from":{"node":"red","port":"color"},"to":{"node":"paint","port":"fill0"}},
            {"from":{"node":"paint","port":"drawing"},"to":{"node":"cel","port":"drawing0"}},
            {"from":{"node":"cel","port":"image"},"to":{"node":"over","port":"foreground"}},
            {"from":{"node":"white","port":"image"},"to":{"node":"over","port":"background"}},
            {"from":{"node":"white","port":"image"},"to":{"node":"cut","port":"image"}},
            {"from":{"node":"cel","port":"image"},"to":{"node":"cut","port":"mask"}}
        ]
    });
    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let shipped = graph(json!({"nodes": whole["nodes"]}));
    let mut engine = project.engine(&shipped).unwrap();
    engine.register("white", WHITE).await.unwrap();
    whole["nodes"].as_array_mut().unwrap().push(white);
    let mut live = engine.live(&graph(whole)).unwrap();
    let ids = ["over", "cut"].map(String::from);
    live.refresh(&ids).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    let mut at =
        |node: &str, x: usize, y: usize| match live.read_buffer(node, "image", None).unwrap() {
            MediaBuffer::Bytes(bytes) => bytes[4 * (y * 40 + x)..][..4].to_vec(),
            other => panic!("{other:?}"),
        };
    assert_eq!(at("cel", 20, 10), [255, 0, 0, 128]);
    assert_eq!(at("cel", 2, 2), [0, 0, 0, 0]);
    assert_eq!(at("over", 20, 10), [255, 127, 127, 255]);
    assert_eq!(at("over", 2, 2), [255, 255, 255, 255]);
    assert_eq!(at("cut", 20, 10), [255, 255, 255, 128]);
    assert_eq!(at("cut", 2, 2)[3], 0);
}

const COMPOSITE: &str = "@gemma/graphics#composite";
const MASK: &str = "@gemma/graphics#mask";
const DELAY: &str = "@gemma/signals#delay";

const INK: &str = r#"globalThis.painted = 0;
export default {
    inputs: { width: input(number(), 1), height: input(number(), 1) },
    outputs: { image: texture(), painted: number() },
    execute({ inputs }) {
        const tick = Math.round(performance.now()), width = inputs.width ?? 1, height = inputs.height;
        return { painted, image: createTexture({ width, height }, () => {
            painted++;
            return Uint8Array.from({ length: 4 * width * height }, (_, i) => [painted, tick, 0, 255][i % 4]);
        }) };
    },
}"#;
const TALLY: &str = r#"let painted = 0;
export default {
    config: { fails: -1 },
    outputs: { image: texture(), painted: number() },
    execute({ config: { fails } }) {
        const tick = Math.round(performance.now());
        return { painted, image: createTexture({ width: 40, height: 1 }, () => {
            painted++;
            if (tick === fails) throw Error("out of ink");
            const pixels = new Uint8Array(160);
            pixels.set([255, 255, 255, 1], 4 * Math.floor(tick / 255));
            return pixels;
        }) };
    },
}"#;
const SIZE: &str = "export default {
    inputs: { image: texture() }, outputs: { width: number() },
    execute: ({ inputs: { image } }) => ({ width: image.texture.width }),
}";

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

async fn run(nodes: Value, wires: &[&str]) -> LiveGraph {
    let end = |end: &str| {
        let (node, port) = end.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let wires = wires.iter().map(|wire| wire.split_once(' ').unwrap());
    let connections: Vec<_> = wires
        .map(|(from, to)| json!({"from": end(from), "to": end(to)}))
        .collect();
    let whole = json!({"simulation_hz": 1000, "nodes": nodes, "connections": connections});
    let graph: Graph = serde_json::from_value(whole).unwrap();
    let mut shipped = Graph::default();
    let nodes = graph.nodes.iter().filter(|n| n.kind.starts_with('@'));
    shipped.nodes.extend(nodes.cloned());
    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut engine = project.engine(&shipped).unwrap();
    let own = [
        ("white", WHITE),
        ("ink", INK),
        ("tally", TALLY),
        ("size", SIZE),
    ];
    for (kind, source) in own {
        engine.register(kind, source).await.unwrap();
    }
    engine.live(&graph).unwrap()
}

fn play(live: &mut LiveGraph, tick: u64, ids: &[&str]) {
    assert!(live.advance_to(ms(tick), usize::MAX).unwrap().reached);
    let ids: Vec<_> = ids.iter().map(|id| id.to_string()).collect();
    live.refresh_at(&ids, ms(tick)).unwrap();
}

fn read(live: &mut LiveGraph, node: &str, port: &str) -> Vec<[u8; 4]> {
    match live.read_buffer(node, port, None).unwrap() {
        MediaBuffer::Bytes(bytes) => bytes.as_chunks().0.to_vec(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn an_animation_paints_only_the_pictures_in_use() {
    let nodes = json!([
        {"id":"front","kind":"ink"}, {"id":"back","kind":"ink","config":{"width":3}},
        {"id":"over","kind":COMPOSITE}, {"id":"cut","kind":MASK}
    ]);
    let wires = [
        "front.image over.foreground",
        "back.image over.background",
        "over.image cut.image",
        "front.image cut.mask",
    ];
    let mut live = run(nodes, &wires).await;
    let mut presenter = Presenter::default();
    let cards = ["over", "cut"].map(String::from);
    for (tick, frames) in [(1000, 1), (1500, 2), (1500, 2), (2100, 3)] {
        play(&mut live, tick, &["over", "cut", "front"]);
        assert_eq!(live.results()["front"]["painted"], 2 * (frames - 1));
        let frame = live.prepare_preview(&cards, None, false)(&mut presenter).unwrap();
        for (id, display) in &frame.displays {
            assert_eq!(display["error"], Value::Null, "{id}");
        }
        let over = read(&mut live, "over", "image");
        let [left, middle, right] = over[..] else {
            panic!("{over:?}")
        };
        assert_eq!(left, right);
        assert_eq!([left[1], middle[1]], [(tick % 256) as u8; 2]);
        assert_eq!(left[0].max(middle[0]), 2 * frames, "{over:?}");
        assert_eq!(left[0].abs_diff(middle[0]), 1, "{over:?}");
        assert_eq!(read(&mut live, "cut", "image"), [[0; 4], middle, [0; 4]]);
    }
}

const TRAIL: [&str; 5] = [
    "tally.image over.foreground",
    "wait.value over.background",
    "over.image cut.image",
    "white.image cut.mask",
    "cut.image wait.value",
];

fn trail(fails: i64) -> Value {
    json!([
        {"id":"tally","kind":"tally","config":{"fails":fails}}, {"id":"white","kind":"white"},
        {"id":"over","kind":COMPOSITE,"config":{"mode":"Add"}}, {"id":"cut","kind":MASK},
        {"id":"wait","kind":DELAY,"config":{"delay":0.001}}
    ])
}

#[tokio::test]
async fn a_trail_paints_on_every_tick_so_it_never_has_to_catch_up() {
    let mut live = run(trail(-1), &TRAIL).await;
    play(&mut live, 10_000, &["cut", "tally"]);
    assert_eq!(live.results()["tally"]["painted"], 10_000);
    let levels = read(&mut live, "cut", "image");
    let expected: Vec<_> = (0..40).map(|i| (10_001 - 255 * i).min(255) as u8).collect();
    let alphas: Vec<_> = levels.iter().map(|pixel| pixel[3]).collect();
    assert_eq!(alphas, expected);

    let nodes = json!([
        {"id":"ink","kind":"ink"}, {"id":"size","kind":"size"},
        {"id":"wait","kind":DELAY,"config":{"delay":0.001}}
    ]);
    let around = [
        "ink.image size.image",
        "size.width wait.value",
        "wait.value ink.width",
    ];
    let mut live = run(nodes, &around).await;
    play(&mut live, 1000, &["ink", "size"]);
    assert_eq!(live.results()["size"]["width"], 1);
    assert_eq!(live.results()["ink"]["painted"], 0);
}

#[tokio::test]
async fn a_failed_picture_stops_a_trail_at_its_tick_and_the_next_one_starts_over() {
    let mut live = run(trail(3), &TRAIL).await;
    for tick in 0..=9 {
        play(&mut live, tick, &["cut"]);
        if tick == 3 {
            assert!(live.errors()["over"].contains("out of ink"));
            assert_eq!(live.results()["cut"]["image"], Value::Null);
            continue;
        }
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
        let ticks = if tick < 3 { tick + 1 } else { tick - 3 };
        assert_eq!(read(&mut live, "cut", "image")[0][3], ticks as u8);
    }
}

#[tokio::test]
async fn a_delay_passes_on_the_picture_of_an_earlier_tick_and_keeps_within_its_limit() {
    let graph = |side: u32, delay: f64| {
        json!([
            {"id":"front","kind":"ink"}, {"id":"back","kind":"ink","config":{"width":side,"height":side}},
            {"id":"over","kind":COMPOSITE}, {"id":"wait","kind":DELAY,"config":{"delay":delay}}
        ])
    };
    let wires = [
        "front.image over.foreground",
        "back.image over.background",
        "over.image wait.value",
    ];
    let mut live = run(graph(2, 0.003), &wires).await;
    play(&mut live, 100, &["wait", "front"]);
    assert_eq!(live.results()["front"]["painted"], 0);
    assert!(read(&mut live, "wait", "value").iter().all(|p| p[1] == 97));

    let mut live = run(graph(2896, 1.), &wires).await;
    let error = live.advance_to(ms(900), usize::MAX).unwrap_err();
    assert!(error.to_string().contains("queue full at wait"), "{error}");
    let sheet = [wires[0], wires[1], "back.image wait.value"];
    let mut live = run(graph(2896, 1.), &sheet).await;
    play(&mut live, 900, &["front"]);
    assert_eq!(live.results()["front"]["painted"], 0);
}
