use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::time::Duration;

const NODES: [(&str, &str); 9] = [
    ("plus", "export default { inputs: { x: number() }, outputs: { y: number() }, execute: ({ inputs: { x } }) => ({ y: (x ?? 0) + 1 }) }"),
    ("told", "export default { inputs: { x: number() }, outputs: { was: string() }, execute: ({ inputs: { x } }) => ({ was: String(x) }) }"),
    ("adds", "export default { remembers: true, inputs: { x: number(), step: number() }, outputs: { y: number(), runs: number() },
        execute: ({ inputs: { x, step }, previous }) => ({ y: (x ?? 0) + (step ?? 0), runs: (previous?.outputs.runs ?? 0) + 1 }) }"),
    ("list", "import { withGaps } from '@gemma/core';
        export default { config: { list: [] }, outputs: { list: array(union(number(), literal(null))) }, execute: ({ config: { list } }) => ({ list: withGaps(list) }) }"),
    ("same", "export default { remembers: true, inputs: { x: number() }, outputs: { y: number() }, execute: ({ inputs: { x } }) => ({ y: x }) }"),
    ("slow", "export default { inputs: { x: number() }, outputs: { y: number() }, async execute({ inputs: { x } }) { return { y: (x ?? 0) + 1 }; } }"),
    ("rows", "export default { config: { list: [] }, outputs: { list: array(array(number())) }, execute: ({ config: { list } }) => ({ list }) }"),
    ("sender", "export default { channel: 'transmits', inputs: { value: any() }, outputs: {}, execute: () => ({}) }"),
    ("receiver", "export default { channel: 'receives', inputs: { value: any() }, outputs: { value: any() }, execute: ({ inputs }) => ({ value: inputs.value ?? null }) }"),
];

fn graph(nodes: Value, cables: &[&str]) -> Value {
    let end = |text: &str| {
        let (node, port) = text.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let cable = |text: &&str| {
        let (from, to) = text.split_once(" > ").unwrap();
        json!({"from": end(from.trim_start_matches('~')), "to": end(to), "late": from.starts_with('~')})
    };
    let cables: Vec<_> = cables.iter().map(cable).collect();
    json!({"simulation_hz": 1000, "nodes": nodes, "connections": cables})
}

fn live(graph: Value) -> LiveGraph {
    let graph: Graph = serde_json::from_value(graph).unwrap();
    let mut engine = Engine::new().unwrap();
    for (kind, source) in NODES {
        engine.register_at(kind, source, None).unwrap();
    }
    engine.live(&graph).unwrap()
}

fn play(live: &mut LiveGraph, ports: &[&str]) -> Value {
    let ports: Vec<_> = ports.iter().map(|at| at.split_once('.').unwrap()).collect();
    let ids: Vec<_> = ports.iter().map(|(node, _)| node.to_string()).collect();
    let mut seen = vec![];
    for tick in 0..3 {
        live.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
        let results = live.results();
        let read = ports.iter().map(|(node, port)| &results[*node][*port]);
        seen.push(json!(read.collect::<Vec<_>>()));
    }
    json!(seen)
}

#[test]
fn the_cable_that_closes_a_loop_brings_what_was_there_a_tick_ago() {
    let nodes = json!([{"id": "a", "kind": "plus"}, {"id": "b", "kind": "plus"}, {"id": "told", "kind": "told"}]);
    let first = json!([[1, 2, "2"], [3, 4, "4"], [5, 6, "6"]]);
    let second = json!([[2, 1, "1"], [4, 3, "3"], [6, 5, "5"]]);
    for (cables, expected) in [
        (["a.y > b.x", "b.y > a.x", "b.y > told.x"], &first),
        (["b.y > a.x", "a.y > b.x", "b.y > told.x"], &second),
        (["~a.y > b.x", "b.y > a.x", "b.y > told.x"], &second),
        (
            ["a.y > b.x", "~b.y > a.x", "~b.y > told.x"],
            &json!([[1, 2, "null"], [3, 4, "2"], [5, 6, "4"]]),
        ),
    ] {
        let mut graph = graph(nodes.clone(), &cables);
        for _ in 0..2 {
            let seen = play(&mut live(graph.clone()), &["a.y", "b.y", "told.was"]);
            assert_eq!(seen, *expected, "{cables:?}");
            graph["nodes"].as_array_mut().unwrap().reverse();
        }
    }
}

#[test]
fn a_loop_closes_at_the_edge_of_a_group_and_on_a_channel() {
    let nodes = json!([{"id": "a", "kind": "plus"}, {"id": "b", "kind": "plus"}, {"id": "told", "kind": "told"}]);
    for (into, out, expected) in [
        ("", "", json!([[1, 2, "1"], [3, 4, "3"], [5, 6, "5"]])),
        ("~", "", json!([[2, 1, "null"], [4, 3, "2"], [6, 5, "4"]])),
        ("", "~", json!([[1, 2, "1"], [3, 4, "3"], [5, 6, "5"]])),
    ] {
        let (into, out) = (format!("{into}a.y > g.in"), format!("{out}g.out > a.x"));
        let cables = [
            &*into,
            "g/in.in > b.x",
            "g/in.in > told.x",
            "b.y > g/out.out",
            &*out,
        ];
        let mut graph = graph(nodes.clone(), &cables);
        graph["groups"] = json!([{"id": "g", "name": "G", "members": ["b", "told"], "inputs": ["in"], "outputs": ["out"]}]);
        assert_eq!(
            play(&mut live(graph), &["a.y", "b.y", "told.was"]),
            expected,
            "{into}, {out}"
        );
    }
    let nodes = json!([
        {"id": "a", "kind": "plus"}, {"id": "send", "kind": "sender", "config": {"transmits": "air"}},
        {"id": "hear", "kind": "receiver", "config": {"receives": "air"}},
        {"id": "too", "kind": "receiver", "config": {"receives": "air"}}, {"id": "told", "kind": "told"},
    ]);
    for (into, expected) in [
        ("", json!([[1, null, "1"], [2, 1, "2"], [3, 2, "3"]])),
        ("~", json!([[1, null, "null"], [2, 1, "1"], [3, 2, "2"]])),
    ] {
        let into = format!("{into}a.y > send.value");
        let mut graph = graph(
            nodes.clone(),
            &[&into, "hear.value > a.x", "too.value > told.x"],
        );
        graph["channels"] = json!([{"id": "air", "name": "Air", "sender": "send"}]);
        assert_eq!(
            play(&mut live(graph), &["a.y", "hear.value", "told.was"]),
            expected,
            "{into}"
        );
    }
}

#[test]
fn items_of_a_list_go_round_a_loop_each_with_its_own_memory() {
    let nodes = json!([{"id": "list", "kind": "list", "config": {"list": [1, 2, null, 4]}}, {"id": "adds", "kind": "adds"}, {"id": "told", "kind": "told"}]);
    let graph = graph(
        nodes,
        &[
            "list.list > adds.step",
            "adds.y > adds.x",
            "~adds.y > told.x",
        ],
    );
    let seen = play(&mut live(graph), &["adds.y", "adds.runs"]);
    let round = |n: i32| json!([[n, 2 * n, 0, 4 * n], [n, n, n.min(2), n]]);
    assert_eq!(seen, json!([round(1), round(2), round(3)]));
}

#[test]
fn a_ring_of_channels_starts_at_the_same_card_in_any_order_of_the_file() {
    let nodes = json!([
        {"id": "a", "kind": "plus"}, {"id": "send-a", "kind": "sender", "config": {"transmits": "one"}},
        {"id": "hear-a", "kind": "receiver", "config": {"receives": "two"}},
        {"id": "b", "kind": "plus"}, {"id": "send-b", "kind": "sender", "config": {"transmits": "two"}},
        {"id": "hear-b", "kind": "receiver", "config": {"receives": "one"}},
    ]);
    let cables = [
        "hear-a.value > a.x",
        "a.y > send-a.value",
        "hear-b.value > b.x",
        "b.y > send-b.value",
    ];
    let mut graph = graph(nodes, &cables);
    graph["channels"] = json!([{"id": "one", "name": "One", "sender": "send-a"}, {"id": "two", "name": "Two", "sender": "send-b"}]);
    for _ in 0..2 {
        let seen = play(&mut live(graph.clone()), &["a.y", "b.y"]);
        assert_eq!(seen, json!([[1, 2], [3, 4], [5, 6]]));
        graph["nodes"].as_array_mut().unwrap().reverse();
    }
}

#[test]
fn an_item_that_is_new_in_a_loop_starts_with_nothing_and_the_others_go_on() {
    for (cables, list, expected) in [
        (
            ["adds.y > same.x", "~same.y > adds.x"],
            json!([[1, 2, 3], [10]]),
            json!([
                [[[4, 8, 3], [40]], 0],
                [[[5, 10, 6], [50]], 0],
                [[[6, 12, 9], [60]], 0]
            ]),
        ),
        (
            ["~adds.y > same.x", "same.y > adds.x"],
            json!([[1, 2, 3], [10, 20]]),
            json!([
                [[null, [40, 80]], 1],
                [[[1, 2, 3], [50, 100]], 0],
                [[[2, 4, 6], [60, 120]], 0]
            ]),
        ),
    ] {
        let of = |list: Value| {
            let nodes = json!([{"id": "rows", "kind": "rows", "config": {"list": list}}, {"id": "adds", "kind": "adds"}, {"id": "same", "kind": "same"}]);
            graph(nodes, &["rows.list > adds.step", cables[0], cables[1]])
        };
        let mut live = live(of(json!([[1, 2], [10, 20]])));
        play(&mut live, &["adds.y"]);
        live.update(&serde_json::from_value(of(list)).unwrap())
            .unwrap();
        let mut seen = vec![];
        for tick in 3..6 {
            live.refresh_at(&["adds".into()], Duration::from_millis(tick))
                .unwrap();
            seen.push(json!([live.results()["adds"]["y"], live.errors().len()]));
        }
        assert_eq!(json!(seen), expected, "{cables:?}");
    }
}

#[test]
fn what_a_background_run_brings_crosses_the_closing_cable_a_tick_later() {
    let nodes = json!([{"id": "slow", "kind": "slow"}, {"id": "a", "kind": "plus"}, {"id": "b", "kind": "plus"}]);
    let mut live = live(graph(
        nodes,
        &["b.y > slow.x", "slow.y > a.x", "~slow.y > b.x"],
    ));
    let ids = ["a", "b"].map(String::from);
    let mut seen = vec![];
    for tick in 0..3 {
        live.step().unwrap();
        live.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        assert!(live.settle(Duration::from_secs(20)).unwrap());
        seen.push(json!([live.results()["a"]["y"], live.results()["b"]["y"]]));
    }
    assert_eq!(json!(seen), json!([[1, 1], [3, 1], [3, 3]]));
}
