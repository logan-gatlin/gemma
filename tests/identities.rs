use gemma::{Engine, Graph, Project};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, path::Path};

const MOVES: [(&str, &str); 20] = [
    ("@gemma/basics#color", "@gemma/graphics#color"),
    ("@gemma/basics#mix", "@gemma/graphics#mix"),
    ("@gemma/geometry#mesh", "@gemma/scene#mesh"),
    ("@gemma/images#composite", "@gemma/graphics#composite"),
    ("@gemma/images#mask", "@gemma/graphics#mask"),
    ("@gemma/math#keyframes", "@gemma/motion#keyframes"),
    ("@gemma/math#repeat", "@gemma/basics#repeat"),
    ("@gemma/signals#alarm", "@gemma/motion#alarm"),
    ("@gemma/signals#boolean", "@gemma/basics#boolean"),
    ("@gemma/signals#button", "@gemma/basics#button"),
    ("@gemma/signals#clock", "@gemma/motion#clock"),
    ("@gemma/signals#compare", "@gemma/math#compare"),
    ("@gemma/signals#equals", "@gemma/math#equals"),
    ("@gemma/signals#logic", "@gemma/math#logic"),
    ("@gemma/signals#progress", "@gemma/motion#progress"),
    ("@gemma/signals#pulse", "@gemma/motion#pulse"),
    (
        "@gemma/space#apply-transform",
        "@gemma/scene#apply-transform",
    ),
    ("@gemma/space#parent", "@gemma/scene#parent"),
    ("@gemma/space#transform", "@gemma/scene#transform"),
    ("@gemma/space#transform-3d", "@gemma/scene#transform-3d"),
];

const HOME: [&str; 32] = [
    "@gemma/basics#number",
    "@gemma/basics#text",
    "@gemma/basics#vector",
    "@gemma/graphics#cel",
    "@gemma/graphics#paint",
    "@gemma/graphics#path",
    "@gemma/graphics#sample-path",
    "@gemma/graphics#select",
    "@gemma/graphics#shape",
    "@gemma/graphics#text-layout",
    "@gemma/graphics#trim-path",
    "@gemma/math#clamp",
    "@gemma/math#math",
    "@gemma/math#remap",
    "@gemma/math#trig",
    "@gemma/motion#falloff",
    "@gemma/motion#stagger",
    "@gemma/scene#attach-to-surface",
    "@gemma/scene#camera",
    "@gemma/scene#distribute",
    "@gemma/scene#instance",
    "@gemma/scene#project",
    "@gemma/scene#render",
    "@gemma/signals#changed",
    "@gemma/signals#counter",
    "@gemma/signals#delay",
    "@gemma/signals#falling-edge",
    "@gemma/signals#hold",
    "@gemma/signals#previous",
    "@gemma/signals#rising-edge",
    "@gemma/signals#sample",
    "@gemma/signals#switch",
];

fn open(file: Value) -> Graph {
    serde_json::from_value(file).unwrap()
}

fn kinds(graph: &Graph) -> Vec<&str> {
    graph.nodes.iter().map(|n| n.kind.as_str()).collect()
}

fn cables(graph: &Graph) -> Vec<String> {
    let wires = graph.connections.iter();
    wires.map(|w| format!("{} > {}", w.from, w.to)).collect()
}

fn wire(from: &str, to: &str) -> Value {
    let end = |end: &str| {
        let (node, port) = end.split_once(' ').unwrap();
        json!({"node":node, "port":port})
    };
    json!({"from":end(from), "to":end(to)})
}

fn put(dir: &Path, file: &str, text: impl ToString) {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text.to_string()).unwrap();
}

fn project(
    names: impl IntoIterator<Item = &'static str>,
    rules: &[(&str, Value)],
) -> (tempfile::TempDir, Project) {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut manifests = std::collections::BTreeMap::<&str, Value>::new();
    for name in names {
        let source = format!(
            "export default {{ outputs: {{ from: string() }}, execute: () => ({{ from: {name:?} }}) }}"
        );
        let Some((package, id)) = name.split_once('#') else {
            put(folder.path(), &format!("nodes/{name}.js"), source);
            continue;
        };
        let manifest = manifests
            .entry(package)
            .or_insert_with(|| json!({"name":package}));
        manifest["gemma"]["nodes"][id] = json!(format!("./{id}.js"));
        let dir = format!("node_modules/{package}");
        put(folder.path(), &format!("{dir}/{id}.js"), source);
    }
    for (package, rules) in rules {
        manifests.get_mut(package).unwrap()["gemma"]["renames"] = rules.clone();
    }
    let mut dependencies = json!({});
    for (package, manifest) in manifests {
        dependencies[package] = json!("*");
        let file = format!("node_modules/{package}/package.json");
        put(folder.path(), &file, manifest);
    }
    let manifest = json!({"private":true, "dependencies":dependencies});
    put(folder.path(), "package.json", manifest);
    let project = Project::open(folder.path()).unwrap();
    (folder, project)
}

fn origins(project: &Project, graph: &Graph) -> Vec<String> {
    let mut engine = project.engine(graph).unwrap();
    let values = engine.compile(graph).unwrap().run().unwrap();
    let from = |id: &String| values[id]["from"].as_str().unwrap().to_owned();
    graph.nodes.iter().map(|n| from(&n.id)).collect()
}

#[test]
fn a_moved_node_changes_nothing_but_the_name_of_its_package() {
    let nodes = MOVES.iter().enumerate().map(|(i, (old, _))| {
        json!({
            "id":format!("n{i}"), "kind":old,
            "config":{"value":0.1 + 0.2, "label":"Größe \"🎛\"", "weights":{"in2":3}, "empty":null},
            "pinned_inputs":["in0", "in7"],
            "input_groups":{"in":{"members":[2, 0, 7], "next":4294967296_u64}}
        })
    });
    let ring = (0..MOVES.len()).map(|i| {
        let next = (i + 1) % MOVES.len();
        wire(&format!("n{i} value.x"), &format!("n{next} in2"))
    });
    let old = json!({
        "simulation_hz":250,
        "nodes":nodes.collect::<Vec<_>>(),
        "connections":ring.collect::<Vec<_>>(),
        "retained_types":{"n0":"number", "n10":{"length":3, "items":"number"}}
    });
    let mut new = old.clone();
    for (node, (_, name)) in new["nodes"].as_array_mut().unwrap().iter_mut().zip(MOVES) {
        node["kind"] = json!(name);
    }

    let graph = open(old);
    assert_eq!(kinds(&graph), MOVES.map(|(_, name)| name));
    assert_eq!(json!(graph), new);
    assert!(graph.notes.is_empty());
    assert_eq!(open(new), graph);
}

#[test]
fn every_other_name_stays_as_it_is() {
    let others = [
        "clock",
        "color",
        "transform",
        "@studio/signals#clock",
        "signals#clock",
        "gemma/signals#clock",
        "@gemma/signals-extra#clock",
        "@gemma/signals#metronome",
        "@gemma/space#orbit",
        "@gemma/images#blur",
        "@gemma/signals#Clock",
        "@gemma/signals#clock-2",
        "@gemma/signals#clock#old",
        "@gemma/basics#clock",
        "@gemma/space#mesh",
        "@gemma/signals#",
        "@gemma/signals",
    ];
    let all = others
        .into_iter()
        .chain(HOME)
        .chain(MOVES.map(|(_, new)| new));
    for kind in all {
        let file = json!({
            "nodes":[{"id":"n", "kind":kind, "config":{"start":1}}],
            "connections":[wire("n value", "n start")]
        });
        let graph = open(file.clone());
        assert_eq!(json!(graph), file, "{kind}");
        assert!(graph.notes.is_empty(), "{kind}");
    }
}

#[test]
fn the_start_of_a_pulse_window_becomes_the_time_of_an_alarm_in_motion() {
    let old = "@gemma/signals#pulse-window";
    let graph = open(json!({
        "nodes":[
            {"id":"n", "kind":"@gemma/basics#number", "config":{"value":2}},
            {"id":"typed", "kind":old, "config":{"start":1.5, "width":200}},
            {"id":"wired", "kind":old, "config":{"start":3, "width":100}},
            {"id":"named", "kind":old, "config":{"start":4}},
            {"id":"timed", "kind":old},
            {"id":"held", "kind":old, "config":{"time":9, "start":5}},
            {"id":"driven", "kind":old, "config":{"time":8, "start":6}},
            {"id":"both", "kind":old, "config":{"time":7}},
            {"id":"go", "kind":"@gemma/signals#button"},
            {"id":"alarm", "kind":"@gemma/signals#alarm", "config":{"time":10, "width":50}},
            {"id":"ringing", "kind":"@gemma/motion#alarm", "config":{"startPressed":false}}
        ],
        "globals":{"Level":{"node":"n", "port":"value"}},
        "bindings":{
            "named":{"start":"Level", "time":"Time"}, "timed":{"start":"Time"},
            "held":{"time":null}, "both":{"time":"Level", "start":"Level"}
        },
        "connections":[
            wire("n value", "wired start"), wire("n value", "driven time"),
            wire("typed value", "driven start"),
            wire("go value", "alarm start"), wire("n value", "alarm time"),
            wire("alarm value", "ringing start"), wire("n value", "ringing time")
        ]
    }));
    let alarm = "@gemma/motion#alarm";
    let mut expected = vec![alarm; 12];
    expected[0] = "@gemma/basics#number";
    expected[8] = "@gemma/basics#button";
    expected[11] = "@gemma/motion#clock";
    assert_eq!(kinds(&graph), expected);
    let configs: Vec<_> = graph.nodes[1..11].iter().map(|n| json!(n.config)).collect();
    assert_eq!(
        configs,
        [
            json!({"width":200, "time":1.5}),
            json!({"width":100, "time":3}),
            json!({"time":4}),
            json!({}),
            json!({"time":5}),
            json!({"time":6}),
            json!({}),
            json!({}),
            json!({"time":10, "width":50}),
            json!({"startPressed":false}),
        ]
    );
    assert_eq!(
        cables(&graph),
        [
            "n.value > wired.time",
            "typed.value > driven.time",
            "go.value > alarm.start",
            "n.value > alarm.time",
            "alarm.value > ringing.start",
            "n.value > ringing.time",
            "n.value > both.time",
            "n.value > named.time",
            "clock.value > timed.time",
        ]
    );
    let changed = "now uses Time for the alarm preset. Its old clock override was removed.";
    assert_eq!(
        graph.notes,
        [
            format!("held {changed} It was held at 9 s."),
            format!("driven {changed} The cable came from n.value."),
            format!("both {changed} It used the name Level."),
            "The name Level is gone. 2 cables from n.value take its place.".into(),
            "The name Time is gone. A cable from clock.value takes its place.".into(),
        ]
    );
    let again = open(json!(graph));
    assert!(again.notes.is_empty());
    assert_eq!(again.nodes, graph.nodes);
    assert_eq!(again.connections, graph.connections);
}

#[test]
fn an_older_conversion_adds_no_second_clock_or_list() {
    for clock in [
        "@gemma/signals#time",
        "@gemma/signals#clock",
        "@gemma/motion#clock",
    ] {
        for pulse in ["@gemma/signals#pulse", "@gemma/motion#pulse"] {
            let graph = open(json!({
                "nodes":[
                    {"id":"pulse", "kind":pulse, "config":{"rate":2}},
                    {"id":"mix", "kind":"@gemma/basics#mix"},
                    {"id":"tint", "kind":"@gemma/basics#mix"},
                    {"id":"late", "kind":"@gemma/signals#delay"},
                    {"id":"now", "kind":clock}
                ],
                "connections":[
                    wire("pulse color", "mix in0"), wire("pulse color", "tint in0"),
                    wire("pulse color.g", "late ms")
                ],
                "bindings":{"late":{"value":"Time"}, "pulse":{"time":"Time"}}
            }));
            assert_eq!(
                kinds(&graph),
                [
                    "@gemma/motion#pulse",
                    "@gemma/graphics#mix",
                    "@gemma/graphics#mix",
                    "@gemma/signals#delay",
                    "@gemma/motion#clock",
                    "@gemma/basics#vector",
                ],
                "{clock} {pulse}"
            );
            assert_eq!(
                cables(&graph),
                [
                    "pulse-rgb.value > mix.in0",
                    "pulse-rgb.value > tint.in0",
                    "pulse.value > late.ms",
                    "pulse.value > pulse-rgb.in0",
                    "pulse.value > pulse-rgb.in1",
                    "pulse.value > pulse-rgb.in2",
                    "now.value > late.value",
                ]
            );
            let again = open(json!(graph));
            assert_eq!(again.nodes, graph.nodes);
            assert_eq!(again.connections, graph.connections);
        }
    }
}

#[test]
fn every_built_in_node_answers_to_its_old_and_new_name() {
    let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    for (old, new) in MOVES {
        assert_eq!(project.resolve(old), Ok(new));
        let (_, id) = new.split_once('#').unwrap();
        assert_eq!(project.resolve(id), Ok(new));
    }
    let names: Vec<_> = MOVES.into_iter().map(|(old, _)| old).chain(HOME).collect();
    let nodes = names.iter().map(|name| json!({"id":name, "kind":name}));
    let mut graph = open(json!({"nodes":nodes.collect::<Vec<_>>()}));
    let current = project.engine(&graph).unwrap().check(&graph).unwrap();
    assert_eq!(current.len(), names.len());
    for (node, name) in graph.nodes.iter_mut().zip(&names) {
        node.kind = (*name).into();
    }
    assert_eq!(
        project.engine(&graph).unwrap().check(&graph).unwrap(),
        current
    );
}

#[test]
fn a_host_opens_an_old_graph_without_the_old_packages() {
    let (_folder, project) = project(MOVES.map(|(_, new)| new).into_iter().chain(HOME), &[]);
    let packages: Vec<_> = project.packages.keys().map(String::as_str).collect();
    assert_eq!(
        packages,
        ["basics", "graphics", "math", "motion", "scene", "signals"]
            .map(|name| format!("@gemma/{name}"))
    );
    let names = MOVES.map(|(old, _)| old).into_iter().chain(HOME);
    let expected = MOVES.map(|(_, new)| new).into_iter().chain(HOME);
    let nodes: Vec<_> = names.map(|name| json!({"id":name, "kind":name})).collect();
    let mut graph = open(json!({"nodes":nodes}));
    let expected: Vec<_> = expected.collect();
    assert_eq!(origins(&project, &graph), expected);
    for node in &mut graph.nodes {
        node.kind.clone_from(&node.id);
    }
    project.apply_renames(&mut graph).unwrap();
    assert_eq!(origins(&project, &graph), expected);

    let error = project.resolve("@gemma/geometry#gone").unwrap_err();
    assert_eq!(error, "Missing node @gemma/geometry#gone");
}

#[test]
fn a_project_can_still_have_the_packages_from_before() {
    let (_folder, project) = project(MOVES.map(|(old, _)| old), &[]);
    let nodes = MOVES.map(|(old, _)| json!({"id":old, "kind":old}));
    let graph = open(json!({"nodes":nodes}));
    assert_eq!(kinds(&graph), MOVES.map(|(_, new)| new));
    assert_eq!(origins(&project, &graph), MOVES.map(|(old, _)| old));
}

#[test]
fn a_node_of_the_project_goes_before_one_that_moved() {
    let names = [
        "clock",
        "@studio/tools#clock",
        "@gemma/signals#clock",
        "@gemma/signals#metronome",
        "@gemma/motion#clock",
        "@gemma/math#logic",
    ];
    let (_folder, project) = project(names, &[]);
    for name in names {
        assert_eq!(project.resolve(name), Ok(name));
    }
    assert_eq!(project.resolve("metronome"), Ok(names[3]));
    let files = names.map(|name| json!({"id":name, "kind":name}));
    let graph = open(json!({"nodes":files}));
    let mut expected = names;
    expected[2] = "@gemma/motion#clock";
    assert_eq!(origins(&project, &graph), expected);
}

#[test]
fn the_rename_rule_of_a_node_moves_with_it() {
    let rule = json!({"pulse-window":{"to":"alarm", "inputs":{"start":"time"}}});
    for (alarm, package) in [
        ("@gemma/motion#alarm", "@gemma/motion"),
        ("@gemma/signals#alarm", "@gemma/signals"),
    ] {
        let names = [alarm, "@gemma/motion#stagger", "@gemma/basics#number"];
        let (_folder, project) = project(names, &[(package, rule.clone())]);
        let mut graph = open(json!({
            "nodes":[
                {"id":"n", "kind":"@gemma/basics#number"},
                {"id":"a", "kind":"a", "config":{"start":2, "width":50}, "pinned_inputs":["start"]},
                {"id":"b", "kind":"b", "config":{"time":3, "start":true}}
            ],
            "connections":[wire("n value", "a start"), wire("a value", "b start")]
        }));
        graph.nodes[1].kind = "@gemma/signals#pulse-window".into();
        graph.nodes[2].kind = "@gemma/signals#alarm".into();
        project.apply_renames(&mut graph).unwrap();
        assert_eq!(graph.nodes[1].kind, alarm);
        assert_eq!(
            json!(graph.nodes[1].config),
            json!({"width":50, "time":2}),
            "{package}"
        );
        assert_eq!(
            graph.nodes[1].pinned_inputs,
            BTreeSet::from(["time".into()])
        );
        assert_eq!(
            json!(graph.nodes[2].config),
            json!({"time":3, "start":true})
        );
        assert_eq!(cables(&graph), ["n.value > a.time", "a.value > b.start"]);
        assert_eq!(project.resolve(&graph.nodes[2].kind), Ok(alarm));
        let again = graph.clone();
        project.apply_renames(&mut graph).unwrap();
        assert_eq!(graph, again);
    }
}

#[test]
fn an_engine_without_a_project_runs_an_old_graph_by_the_new_names() {
    let mut engine = Engine::new().unwrap();
    for (kind, value) in [
        ("@gemma/motion#clock", "7"),
        ("@gemma/math#compare", "inputs.a + 1"),
    ] {
        let source = format!(
            "export default {{ inputs: {{ a: number() }}, outputs: {{ value: number() }}, \
             execute: ({{ inputs }}) => ({{ value: {value} }}) }}"
        );
        engine.register_at(kind, &source, None).unwrap();
    }
    let graph = open(json!({
        "nodes":[
            {"id":"clock", "kind":"@gemma/signals#clock"},
            {"id":"next", "kind":"@gemma/signals#compare"}
        ],
        "connections":[wire("clock value", "next a")]
    }));
    let values = engine.compile(&graph).unwrap().run().unwrap();
    assert_eq!(values["next"]["value"], 8);
}
