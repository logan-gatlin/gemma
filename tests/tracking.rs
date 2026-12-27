use crate::common::{every_ms, node_path};
use gemma::{LiveGraph, MediaBuffer, Project};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn settled(kinds: &[(&str, &str)], nodes: Value) -> LiveGraph {
    let project = Project::open(ROOT).unwrap();
    let mut engine = project.engine(&Default::default()).unwrap();
    for (kind, source) in kinds {
        let source = source.replace("ROOT", ROOT);
        engine.register_at(kind, &source, None).unwrap();
    }
    let graph = every_ms(nodes);
    let ids: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
    let mut graph = engine.live(&graph).unwrap();
    graph.step().unwrap();
    assert!(graph.settle(Duration::from_secs(30)).unwrap());
    let tick = graph.step().unwrap().tick.unwrap();
    graph.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
    assert_eq!(graph.errors(), &Default::default());
    graph
}

#[test]
fn a_mask_lies_where_the_joints_are() {
    let photo = "export default {
        outputs: { image: texture() },
        execute: () => ({ image: { width: 100, height: 60, data: new Uint8Array(24000).fill(255) } }),
    };";
    let person = format!(
        "import body, {{ find }} from '{}';
        import {{ person }} from 'ROOT/tests/fixtures/tracking.js';
        export default person(body, find);",
        node_path("track-body")
    );
    let picks = json!({ "picks": ["Nose", "Left hip"] });
    let mut graph = settled(
        &[("photo", photo), ("person", &person)],
        json!({
            "photo": { "kind": "photo" },
            "one": { "kind": "person", "settings": picks, "inputs": { "image": "photo.image" } },
            "none": { "kind": "person", "settings": picks },
        }),
    );
    let MediaBuffer::Bytes(mask) = graph.read_buffer("one", "mask", Some("r8")).unwrap() else {
        panic!("a mask is a picture");
    };
    let results = graph.results();
    let at = |name: &str| {
        let [x, y] = [0, 1].map(|i| results["one"][name][i].as_f64().unwrap());
        mask[100 * (30.0 - y) as usize + (50.0 + x) as usize]
    };
    assert_eq!((at("Nose"), at("Left hip"), mask[0]), (255, 0, 0));
    for port in ["bodies", "bones", "mask", "Nose"] {
        assert_eq!(results["none"][port], Value::Null, "{port}");
    }
}

#[test]
fn a_small_model_is_read_with_all_its_weights() {
    let source = "import { net } from 'ROOT/tests/fixtures/tracking.js';
        export default { outputs: { found: array(boolean()) }, execute: () => ({ found: net() }) };";
    let graph = settled(&[("net", source)], json!({ "net": { "kind": "net" } }));
    assert_eq!(graph.results()["net"]["found"], json!([true, true]));
}
