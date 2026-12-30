use crate::fixture::Fixture;
use crate::{
    common::{every_ms, graphics},
    patience::until,
};
use gemma::{Engine, LiveGraph, MediaBuffer, Presenter};
use serde_json::{Value, json};
use std::time::Duration;

const INK: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    import { texture } from '@gemma/core/internal.ts';
    import { fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    let painted = 0;
    export default class {
        static test = 'out image:texture cut:texture painted:number';
        execute() {
            const tick = Math.round(performance.now());
            const ink = width => fromRecord(texture(), { width, height: 1, data: () => {
                painted++;
                return Uint8Array.from({ length: 4 * width }, (_, i) => [painted, tick, 0, 255][i % 4]);
            } });
            const back = ink(3), front = ink(1);
            const { image } = pass(`input back: texture;
                input front: texture;
                fn draw(at: vec2f) -> vec4f {
                    return select(textureLoad(back, vec2i(at), 0), textureLoad(front, vec2i(0), 0), i32(at.x) == 1);
                }`, { back, front });
            const { image: cut } = pass(`input image: texture;
                input mask: texture;
                fn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0) * select(0, textureLoad(mask, vec2i(0), 0).a, i32(at.x) == 1); }`, { image, mask: front });
            return [{ painted, image, cut }];
        }
    };";
const TRAIL: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        static test = 'in before:texture; out image:texture';
        execute([{ before }]) {
            const tick = Math.round(performance.now());
            const ink = { width: 1, height: 1, data: () => {
                if (tick === 3) throw Error('out of ink');
                return Uint8Array.of(255, 255, 255, 1);
            } };
            return [pass(`input ink: texture;
                input before: texture;
                fn draw(at: vec2f) -> vec4f { return textureLoad(ink, vec2i(0), 0) + textureLoad(before, vec2i(0), 0); }`, { ink, before })];
        }
    };";

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

async fn run(source: &str, inputs: Value) -> LiveGraph {
    let graph = every_ms(json!({"n":{"kind":"probe","inputs":inputs}}));
    let mut engine = Engine::new().unwrap();
    engine
        .fixture("probe", source.replace("ROOT", env!("GEMMA_TEST_ROOT")))
        .unwrap();
    engine.compile(&graph).unwrap().run().unwrap();
    engine.live(&graph).unwrap()
}

fn play(live: &mut LiveGraph, tick: u64) {
    assert!(live.advance_to(ms(tick), usize::MAX).unwrap().reached);
    live.refresh_at(&["n".into()], ms(tick)).unwrap();
}

fn read(live: &mut LiveGraph, port: &str) -> Vec<[u8; 4]> {
    until(|| match live.read_buffer("n", port, None) {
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
    let mut live = run(INK, json!({})).await;
    let mut presenter = Presenter::default();
    let cards = ["n".to_owned()];
    for (tick, frames) in [(100, 1), (150, 2), (150, 2), (210, 3)] {
        play(&mut live, tick);
        assert_eq!(live.results()["n"]["painted"][0], 2 * (frames - 1));
        let frame = live.prepare_preview(&cards, None, false)(&mut presenter).unwrap();
        for (id, display) in &frame.displays {
            assert_eq!(display["error"], Value::Null, "{id}");
        }
        let over = read(&mut live, "image");
        let [left, middle, right] = over[..] else {
            panic!("{over:?}")
        };
        assert_eq!(left, right);
        assert_eq!([left[1], middle[1]], [(tick % 256) as u8; 2]);
        assert_eq!(left[0].max(middle[0]), 2 * frames, "{over:?}");
        assert_eq!(left[0].abs_diff(middle[0]), 1, "{over:?}");
        assert_eq!(read(&mut live, "cut"), [[0; 4], middle, [0; 4]]);
    }
}

#[tokio::test]
async fn a_failed_picture_stops_a_trail_at_its_tick_and_the_next_one_starts_over() {
    if !graphics() {
        return;
    }
    let mut live = run(TRAIL, json!({"before":"n.image"})).await;
    for tick in 0..=9 {
        play(&mut live, tick);
        if tick == 3 {
            assert!(live.errors()["n"].contains("out of ink"));
            assert_eq!(live.results()["n"]["image"][0], Value::Null);
            continue;
        }
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
        let ticks = if tick < 3 { tick + 1 } else { tick - 3 };
        assert_eq!(read(&mut live, "image")[0][3], ticks as u8);
    }
}
