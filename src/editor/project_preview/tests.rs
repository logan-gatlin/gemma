use super::*;
use serde_json::json;
use std::fs;

fn library() -> Kinds {
    Kinds {
        open: None,
        shipped: Shelf::shipped,
    }
}

fn nothing() -> Kinds {
    Kinds {
        open: None,
        shipped: || None,
    }
}

fn node(id: &str, kind: &str, config: serde_json::Value) -> serde_json::Value {
    json!({ "id": id, "kind": kind, "config": config })
}

fn workspace(nodes: &[serde_json::Value], places: serde_json::Value) -> String {
    let wires: [serde_json::Value; 0] = [];
    json!({
        "version": 1,
        "graph": { "nodes": nodes, "connections": wires },
        "layout": { "positions": places },
    })
    .to_string()
}

fn red(r: f64) -> String {
    let color = node(
        "color",
        "@gemma/graphics#color",
        json!({ "color": [r, 0.1, 0.1] }),
    );
    workspace(&[color], json!({ "color": [0, 0] }))
}

fn pictures(dir: &Path) -> usize {
    let files = fs::read_dir(dir).unwrap();
    files
        .filter(|file| file.as_ref().unwrap().path().extension().is_some())
        .count()
}

#[test]
fn a_file_that_is_no_workspace_has_no_picture() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().join("some.json");
    let see = |bytes: &[u8]| {
        fs::write(&path, bytes).unwrap();
        find(&path, None, library)
    };
    assert_eq!(find(&path, None, nothing), None);
    assert_eq!(find(folder.path(), None, nothing), None);
    let good = red(0.9);
    for bytes in [
        "",
        "null",
        "{}",
        "[1, 2",
        "{\"version\": 2}",
        &good[..good.len() / 2],
    ] {
        assert_eq!(see(bytes.as_bytes()), None, "{bytes}");
    }
    assert_eq!(see(&[0xff; 64]), None);
    assert_eq!(see(workspace(&[], json!({})).as_bytes()), None);
    let long = "x".repeat(100_000);
    assert_eq!(
        see(workspace(&[node(&long, "a", json!({}))], json!({})).as_bytes()),
        None
    );
    let file = fs::File::create(&path).unwrap();
    file.set_len(1 << 40).unwrap();
    assert_eq!(find(&path, None, nothing), None);
}

#[test]
fn odd_settings_and_places_still_make_a_picture() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().join("odd.json");
    let many: Vec<f64> = vec![0.5; 100_000];
    let nodes = [
        node(
            "a",
            "@gemma/graphics#color",
            json!({ "color": "blue", "more": many }),
        ),
        node("b", "@gemma/motion#keyframes", json!({ "keys": 7 })),
        node(
            "c",
            "../up",
            json!({ "list": many, "text": "y".repeat(1_000_000) }),
        ),
        node(
            "d",
            "nowhere#to-be-found",
            json!({ "size": 1e300, "on": true }),
        ),
    ];
    let places = json!({ "a": [1e30, 0], "b": [-200000, 4], "c": [0, 0] });
    fs::write(&path, workspace(&nodes, places)).unwrap();
    assert!(find(&path, None, library).is_some());
    assert!(find(&path, None, nothing).is_some());
}

#[test]
fn a_picture_belongs_to_one_state_of_one_file() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let cache = folder.path().join("cache");
    let store = Store::at(&cache);
    let see = |path: &Path| find(path, Some(&store), library).unwrap();
    let paths = ["one", "two"].map(|name| {
        fs::create_dir(folder.path().join(name)).unwrap();
        folder.path().join(name).join("workspace.json")
    });
    fs::write(&paths[0], red(0.9)).unwrap();
    fs::write(&paths[1], red(0.2)).unwrap();
    let first = see(&paths[0]);
    assert_ne!(first, see(&paths[1]));
    assert_eq!(first, see(&paths[0]));
    assert_eq!(pictures(&cache), 2);

    let file = File::read(&paths[0]).unwrap();
    let shown = encode(Pixmap::new(8, 5).unwrap()).unwrap();
    store
        .save(&file.path, Origin::Output, &file.graph, &shown)
        .unwrap();
    assert_eq!(see(&paths[0]), shown);
    fs::write(&paths[0], red(0.5)).unwrap();
    let changed = see(&paths[0]);
    assert!(changed != shown && changed != first);

    for file in fs::read_dir(&cache).unwrap() {
        fs::write(file.unwrap().path(), "not a picture").unwrap();
    }
    assert_eq!(see(&paths[0]), changed);
    let nowhere = Store::at(paths[0].join("cache"));
    assert_eq!(find(&paths[0], Some(&nowhere), library).unwrap(), changed);
}

#[test]
fn the_cache_does_not_grow_without_end() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let store = Store::at(folder.path());
    let png = encode(Pixmap::new(2, 2).unwrap()).unwrap();
    for i in 0..store::MOST_FILES + 20 {
        let path = PathBuf::from(format!("/projects/{i}.json"));
        store.save(&path, Origin::Drawn, "state", &png).unwrap();
    }
    assert_eq!(pictures(folder.path()), store::MOST_FILES);
}

fn opened(path: &Path) -> Moment {
    let sources = Paths::of(path, None).read().unwrap();
    let project = sources.project.clone();
    let (mut doc, mut catalog) = Catalog::open(sources).unwrap();
    let file = Workspace::parse(&fs::read(path).unwrap()).unwrap();
    let mut layout = file.apply(&mut doc, &mut catalog).unwrap().layout;
    layout.complete(&doc.graph);
    let kinds = doc.graph.nodes.iter();
    let displays = kinds.map(|node| {
        let display = catalog.entries[&node.kind].display.clone();
        (node.id.clone(), display)
    });
    let (order, expanded) = layout.stack();
    Moment {
        path: path.to_owned(),
        project,
        interfaces: doc.live.interfaces().clone(),
        displays: displays.collect(),
        positions: layout.places()[0].clone(),
        order: order.to_vec(),
        expanded,
        graph: doc.graph,
        library: catalog.entries,
    }
}

#[test]
fn no_card_hides_another_one_in_a_new_project() {
    let starter = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/editor/starter.json");
    let moment = opened(&starter);
    let kinds = |node: &Node| moment.library.get(&node.kind).cloned();
    let crowded = moment.canvas(&kinds).crowded();
    assert!(
        crowded.iter().all(|(.., way)| *way == Pos::default()),
        "{crowded:?}"
    );
}

#[test]
fn a_picture_is_only_kept_for_the_state_that_it_shows() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().join("workspace.json");
    let cache = folder.path().join("cache");
    let file = json!({
        "version": 1,
        "graph": {
            "nodes": [
                node("number", "@gemma/basics#number", json!({ "value": 3 })),
                node("math", "@gemma/math#math", json!({})),
            ],
            "connections": [{
                "from": { "node": "number", "port": "value" },
                "to": { "node": "math", "port": "a" },
            }],
        },
        "layout": {},
    });
    let write = |file: &serde_json::Value| fs::write(&path, file.to_string()).unwrap();
    write(&file);
    let store = Store::at(&cache);
    let kept = || {
        let state = File::read(&path).unwrap();
        store.load(&state.path, Origin::Cards, &state.canvas)
    };
    let mut setting = file.clone();
    setting["graph"]["nodes"][0]["config"]["value"] = json!(12.5);
    let mut wire = file.clone();
    wire["graph"]["connections"].as_array_mut().unwrap().pop();
    let mut rate = file.clone();
    rate["graph"]["simulation_hz"] = json!(24);
    for other in [setting, wire, rate] {
        let moment = opened(&path);
        write(&other);
        assert!(!moment.keep(&store));
        assert_eq!(kept(), None);
        write(&file);
    }
    opened(&path).keep(&store);
    assert!(kept().is_some());
}

#[test]
fn gemma_knows_its_own_nodes_whatever_project_is_open() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().join("workspace.json");
    let file = |kind: &str| {
        let node = node("curve", kind, json!({}));
        fs::write(&path, workspace(&[node], json!({}))).unwrap();
    };
    let store = Store::at(folder.path().join("cache"));
    let bare = || {
        let shelf = Shelf::open(&Library::new(), Arc::default());
        Kinds {
            open: Some(Arc::new(shelf)),
            shipped: Shelf::shipped,
        }
    };
    file("@gemma/motion#keyframes");
    let makeshift = find(&path, Some(&store), nothing).unwrap();
    let face = find(&path, Some(&store), bare).unwrap();
    assert_ne!(face, makeshift);
    assert_eq!(find(&path, Some(&store), bare).unwrap(), face);
    file("keyframes");
    assert_eq!(find(&path, None, bare).unwrap(), face);
    fs::create_dir(folder.path().join("nodes")).unwrap();
    let own = folder.path().join("nodes/keyframes.js");
    fs::write(&own, "throw new Error('looking runs nothing')").unwrap();
    assert_ne!(find(&path, None, bare).unwrap(), face);
    let ours = "export { default } from \"../../../libraries/motion/keyframes.js\";";
    fs::write(&own, ours).unwrap();
    assert_eq!(find(&path, None, bare).unwrap(), face);
}
