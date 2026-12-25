use crate::{
    common::{graphics, library_node},
    patience::until,
};
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Presenter};
use serde_json::{Value, json};
use std::time::Duration;

const CUT: &str = "
    import { pass } from 'ROOT/libraries/graphics/pass.js';
    export default {
        inputs: { image: texture(), mask: texture() }, outputs: { image: texture() },
        execute: ({ inputs: { image, mask } }) => ({ image: pass({ ...image.texture, images: [image, mask], code: `fn draw(at: vec2f) -> vec4f {
            return textureLoad(image0, vec2i(at), 0) * select(0, textureLoad(image1, vec2i(0), 0).a, i32(at.x) == 1); }` }) }),
    };";
const WAIT: &str = "export default {
    delay: 'delay', inputs: { value: texture(), delay: input(number(), 0.001) }, outputs: { value: texture() },
    execute: ({ forward }) => ({ value: forward('value') }),
};";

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
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("composite", library_node("composite")),
        ("cut", CUT.replace("ROOT", env!("CARGO_MANIFEST_DIR"))),
        ("wait", WAIT.into()),
        ("ink", INK.into()),
        ("tally", TALLY.into()),
        ("size", SIZE.into()),
    ] {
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
    until(|| match live.read_buffer(node, port, None) {
        Ok(MediaBuffer::Bytes(bytes)) => Ok(bytes.as_chunks().0.to_vec()),
        Err(error) if error.to_string().contains("still at work") => Err(error),
        other => panic!("{other:?}"),
    })
}

#[tokio::test]
async fn an_animation_paints_only_the_pictures_in_use() {
    if !graphics() {
        return;
    }
    let nodes = json!([
        {"id":"front","kind":"ink"}, {"id":"back","kind":"ink","config":{"width":3}},
        {"id":"over","kind":"composite"}, {"id":"cut","kind":"cut"}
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
        let frame = live.prepare_preview(&cards, None, false, None)(&mut presenter).unwrap();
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

const TRAIL: [&str; 3] = [
    "tally.image over.foreground",
    "wait.value over.background",
    "over.image wait.value",
];

fn trail(fails: i64) -> Value {
    json!([
        {"id":"tally","kind":"tally","config":{"fails":fails}},
        {"id":"over","kind":"composite","config":{"mode":"Add"}}, {"id":"wait","kind":"wait"}
    ])
}

#[tokio::test]
async fn a_failed_picture_stops_a_trail_at_its_tick_and_the_next_one_starts_over() {
    if !graphics() {
        return;
    }
    let mut live = run(trail(3), &TRAIL).await;
    for tick in 0..=9 {
        play(&mut live, tick, &["over"]);
        if tick == 3 {
            assert!(live.errors()["over"].contains("out of ink"));
            assert_eq!(live.results()["over"]["image"], Value::Null);
            continue;
        }
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
        let ticks = if tick < 3 { tick + 1 } else { tick - 3 };
        assert_eq!(read(&mut live, "over", "image")[0][3], ticks as u8);
    }
}

#[tokio::test]
async fn a_delay_passes_on_the_picture_of_an_earlier_tick_and_draws_no_other() {
    if !graphics() {
        return;
    }
    let graph = |side: u32, delay: f64| {
        json!([
            {"id":"front","kind":"ink"}, {"id":"back","kind":"ink","config":{"width":side,"height":side}},
            {"id":"over","kind":"composite"}, {"id":"wait","kind":"wait","config":{"delay":delay}}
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

    let sheet = [wires[0], wires[1], "back.image wait.value"];
    for wires in [&wires, &sheet] {
        let mut live = run(graph(2896, 1.), wires).await;
        play(&mut live, 900, &["front"]);
        assert_eq!(live.results()["front"]["painted"], 0);
    }
}
