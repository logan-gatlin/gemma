use crate::common::{every_ms, node_path, signature};
use crate::fixture::Fixture;
use gemma::{LiveGraph, MediaBuffer, Project};
use serde_json::{Value, json};
use std::time::Duration;

const ROOT: &str = env!("GEMMA_TEST_ROOT");

fn settled(kinds: &[(&str, &str, Option<&str>)], nodes: Value) -> LiveGraph {
    let project = Project::open(ROOT).unwrap();
    let mut engine = project.engine(&Default::default()).unwrap();
    for (kind, source, tracker) in kinds {
        let source = source.replace("ROOT", ROOT);
        if let Some(name) = tracker {
            engine
                .register_signed_at(kind, &source, None, Some(signature(name)))
                .unwrap();
        } else {
            engine.fixture(kind, source).unwrap();
        }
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
    let photo = "export default class {
        static test = 'out image:texture';
        execute() { return [{ image: { width: 100, height: 60, data: new Uint8Array(24000).fill(255) } }]; }
    };";
    let person = format!(
        "import {{ body }} from '{}';
        import {{ person }} from 'ROOT/tests/fixtures/tracking.js';
        export default person(body);",
        node_path("track-body")
    );
    let picks = json!({ "picks": ["Nose"] });
    let mut graph = settled(
        &[
            ("photo", photo, None),
            ("person", &person, Some("track-body")),
        ],
        json!({
            "photo": { "kind": "photo" },
            "one": { "kind": "person", "values": picks, "inputs": { "image": "photo.image" } },
            "none": { "kind": "person", "values": picks },
        }),
    );
    let MediaBuffer::Bytes(mask) = graph.read_buffer("one", "mask", Some("r8")).unwrap() else {
        panic!("a mask is a picture");
    };
    let results = graph.results();
    let at = |name: &str| {
        let [x, y] = [0, 1].map(|i| results["one"][name][0][i].as_f64().unwrap());
        mask[100 * (30.0 - y) as usize + (50.0 + x) as usize]
    };
    assert_eq!((at("Nose"), at("Left hip"), mask[0]), (255, 0, 0));
    for port in ["bodies", "bones", "mask", "Nose"] {
        assert_eq!(results["none"][port], json!([null]), "{port}");
    }
}

#[test]
fn a_tilted_face_is_found_where_it_was_drawn() {
    let photo = "import { portrait } from 'ROOT/tests/fixtures/tracking.js';
        const empty = { width: 200, height: 120, data: new Uint8Array(96000).fill(255) };
        export default class {
            shown = true;
            static test = 'fields shown:boolean; in shown; out image:texture';
            execute(rows) { return rows.map(({ shown }) => ({ image: shown ? portrait() : empty })); }
        };";
    let face = format!(
        "import {{ face }} from '{}';
        import {{ portrayed }} from 'ROOT/tests/fixtures/tracking.js';
        export default portrayed(face);",
        node_path("track-face")
    );
    let picks = json!({ "picks": ["Right pupil", "Left pupil", "Upper lip"] });
    let graph = settled(
        &[("photo", photo, None), ("face", &face, Some("track-face"))],
        json!({
            "photo": { "kind": "photo" },
            "wall": { "kind": "photo", "values": { "shown": false } },
            "one": { "kind": "face", "values": picks, "inputs": { "image": "photo.image" } },
            "nobody": { "kind": "face", "values": picks, "inputs": { "image": "wall.image" } },
            "none": { "kind": "face", "values": picks },
        }),
    );
    let results = graph.results();
    for (name, x, y) in [
        ("Right pupil", -30.0, 20.0),
        ("Left pupil", 4.0, 8.0),
        ("Upper lip", -20.0, -16.0),
    ] {
        let [across, up] = [0, 1].map(|i| results["one"][name][0][i].as_f64().unwrap());
        assert!((across - x).hypot(up - y) < 2.0, "{name}: {across}, {up}");
        assert_eq!(results["nobody"][name], json!([null]));
    }
    assert_eq!(results["nobody"]["faces"], json!([[]]));
    for port in ["faces", "outlines", "mesh", "Upper lip"] {
        assert_eq!(results["none"][port], json!([null]), "{port}");
    }
}

#[test]
fn a_small_model_is_read_with_all_its_weights() {
    let source = "import { net } from 'ROOT/tests/fixtures/tracking.js';
        export default class { static test = 'out found:boolean[]'; execute() { return [{ found: net() }]; } }";
    let graph = settled(
        &[("net", source, None)],
        json!({ "net": { "kind": "net" } }),
    );
    assert_eq!(graph.results()["net"]["found"], json!([[true, true, true]]));
}
