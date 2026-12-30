use crate::common::{every_ms, node_file};
use crate::fixture::Fixture;
use crate::patience::{LONG, until};
use gemma::{MediaBuffer, Project};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("GEMMA_TEST_ROOT");

#[test]
fn what_is_near_has_a_small_distance() {
    let photo = "export default class {
        static test = 'out image:texture';
        execute() {
            const data = Array.from({ length: 5000 }, (_, i) => [...Array(3).fill(i % 100 < 50 ? 255 : 0), i < 1000 ? 0 : 255]);
            return [{ image: { width: 100, height: 50, data: Uint8Array.from(data.flat()) } }];
        }
    };";
    let depth = format!(
        "import FindDepth, {{ eye }} from {:?};
        const module = 'file://{ROOT}/tests/fixtures/depth.js', small = {{ ...eye, missing: () => [], module }};
        export default class extends FindDepth {{ model() {{ return small; }} }}",
        node_file("find-depth")
    );
    let mut engine = Project::open(ROOT)
        .unwrap()
        .engine(&Default::default())
        .unwrap();
    engine.fixture("photo", photo).unwrap();
    engine
        .register_signed_at(
            "depth",
            &depth,
            None,
            Some(crate::common::signature("find-depth")),
        )
        .unwrap();
    let graph = every_ms(json!({
        "photo": { "kind": "photo" },
        "one": { "kind": "depth", "inputs": { "image": "photo.image" } },
        "none": { "kind": "depth" },
    }));
    let mut graph = engine.live(&graph).unwrap();
    let ids = ["photo", "one", "none"].map(Into::into);
    until(|| {
        assert!(graph.settle(LONG).unwrap());
        let tick = graph.step().unwrap().tick.unwrap();
        graph.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        !graph.results()["one"]["depthMap"][0].is_null()
    });
    assert_eq!(graph.errors(), &Default::default());
    let MediaBuffer::F32(map) = graph.read_buffer("one", "depthMap", Some("r32f")).unwrap() else {
        panic!("a depth map is a picture");
    };
    let at = |x: usize, y: usize| map[100 * y + x].round();
    assert_eq!([at(20, 30), at(80, 30), at(20, 4)], [500.0, 5000.0, 5000.0]);
    for port in ["image", "depthMap"] {
        assert_eq!(graph.results()["none"][port][0], Value::Null);
    }
}
