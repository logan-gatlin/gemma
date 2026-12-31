use crate::common::{graph, graphics, library_node};
use crate::fixture::Fixture;
use gemma::{Endpoint, Engine, MediaBuffer};
use serde_json::{Value, json};

const SIDE: usize = 256;
const PUSH: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        x = 128;
        static test = 'fields x:number; in x; out push:texture walls:texture';
        execute({ x }) {
            const frame = Math.round(performance.now() * 0.06);
            const { image, push } = pass(`input x: f32;
                output push: vec2f;
                fn draw(at: vec2f) -> vec4f {
                    let far = length(at - vec2f(x, 128)) / 30;
                    push = vec2f(-6, -2) * smoothstep(1.5, 0, far);
                    return vec4f(step(abs(at.x - 128), 8));
                }`, { x, size: [256, 256] });
            return { push: frame === 1 ? push : undefined, walls: this.walls ??= image };
        }
    };";

async fn flows(fluid: Value, x: usize, frames: &[u32]) -> Option<Vec<Vec<f32>>> {
    if !graphics() {
        return None;
    }
    let mut engine = Engine::new().unwrap();
    let push = PUSH.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("push", push).unwrap();
    engine
        .register("fluid", library_node("fluid"))
        .await
        .unwrap();
    let nodes = json!({ "push": { "kind": "push", "values": { "x": x } }, "fluid": fluid });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    let [node, port] = ["fluid", "motionMap"].map(String::from);
    plan.export_only(&Endpoint { node, port }, 60).unwrap();
    let mut seen = vec![];
    for frame in 0..=*frames.last().unwrap() {
        plan.run_frame(frame, 60).unwrap();
        if frames.contains(&frame) {
            let map = plan.read_buffer("fluid", "motionMap", Some("rg32f"));
            let MediaBuffer::F32(map) = map.unwrap() else {
                panic!("no numbers")
            };
            seen.push(map);
        }
    }
    Some(seen)
}

fn most<'a>(numbers: impl IntoIterator<Item = &'a f32>) -> f32 {
    numbers.into_iter().fold(0., |most, n| most.max(n.abs()))
}

#[tokio::test]
async fn a_push_flows_on_without_piling_up_calms_down_and_is_the_same_every_time() {
    let fluid = json!({
        "kind": "fluid", "inputs": { "push": "push.push" }, "values": { "swirl": 1, "fade": 0.1 }
    });
    let Some(seen) = flows(fluid.clone(), 128, &[1, 4, 37]).await else {
        return;
    };
    let at = |x: usize, y: usize, axis: usize| seen[0][2 * (y * SIDE + x) + axis];
    let middle = at(128, 128, 0);
    assert!((-6. ..-2.).contains(&middle), "{middle}");
    for (left, top, side) in [(100, 90, 40), (128, 128, 24), (60, 100, 90)] {
        let (mut out, mut through) = (0., 0.);
        for i in 0..side {
            let ways = [
                at(left + side, top + i, 0),
                -at(left, top + i, 0),
                at(left + i, top + side, 1),
                -at(left + i, top, 1),
            ];
            out += ways.iter().sum::<f32>();
            through += ways.iter().map(|way| way.abs()).sum::<f32>();
        }
        assert!(out.abs() < 0.05 * through, "{out} of {through}");
    }
    assert!(most(&seen[1]) > 0.1 && most(&seen[2]) < 0.05);
    assert!(flows(fluid, 128, &[1, 4, 37]).await.unwrap() == seen);
}

#[tokio::test]
async fn a_wall_lets_nothing_through() {
    let fluid =
        json!({ "kind": "fluid", "inputs": { "push": "push.push", "walls": "push.walls" } });
    let Some(seen) = flows(fluid, 70, &[5]).await else {
        return;
    };
    let [before, within, behind] = [0..120, 122..134, 136..SIDE].map(|columns| {
        let own = (0..seen[0].len()).filter(|i| columns.contains(&(i / 2 % SIDE)));
        most(own.map(|i| &seen[0][i]))
    });
    assert!(before > 0.5 && within < 1e-6 && behind < 0.002 * before);
}
