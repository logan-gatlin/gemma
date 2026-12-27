use crate::common::every_ms;
use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::time::Duration;

const NODES: [(&str, &str); 9] = [
    ("plus", "export default { inputs: { x: number() }, outputs: { y: number() }, execute: ({ x }) => ({ y: (x ?? 0) + 1 }) }"),
    ("told", "export default { inputs: { x: number() }, outputs: { was: string() }, execute: ({ x }) => ({ was: String(x) }) }"),
    ("adds", "export default { inputs: { x: number(), step: number() }, outputs: { y: number(), runs: number() },
        execute: ({ x, step }, last) => ({ y: (x ?? 0) + (step ?? 0), runs: (last.runs ?? 0) + 1 }) }"),
    ("list", "export default { settings: { list: setting(any(), []) }, outputs: { list: array(number()) }, execute: ({ list }) => ({ list }) }"),
    ("same", "export default { inputs: { x: number() }, outputs: { y: number() }, execute: ({ x }) => ({ y: x }) }"),
    ("slow", "export default { inputs: { x: number() }, outputs: { y: number() }, async execute({ x }) { return { y: (x ?? 0) + 1 }; } }"),
    ("rows", "export default { settings: { list: setting(any(), []) }, outputs: { list: array(array(number())) }, execute: ({ list }) => ({ list }) }"),
    (gemma::TRANSMITTER, "import { write } from '@gemma/core'; export default { settings: { transmits: setting(string()) }, inputs: { value: any() }, outputs: {}, execute({ transmits, value }) { write(transmits, value); } }"),
    (gemma::RECEIVER, "import { read } from '@gemma/core'; export default { settings: { receives: setting(string()) }, outputs: { value: any() }, execute: ({ receives }) => ({ value: read(receives) }) }"),
];

fn live(graph: &Graph) -> LiveGraph {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in NODES {
        engine.register_at(kind, source, None).unwrap();
    }
    engine.live(graph).unwrap()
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
    let first = json!([[1, 2, "2"], [3, 4, "4"], [5, 6, "6"]]);
    let second = json!([[2, 1, "1"], [4, 3, "3"], [6, 5, "5"]]);
    for (a, b, told, swap, expected) in [
        ("b.y", "a.y", "b.y", true, &first),
        ("b.y", "a.y", "b.y", false, &second),
        ("b.y", "~a.y", "b.y", true, &second),
        (
            "~b.y",
            "a.y",
            "~b.y",
            true,
            &json!([[1, 2, "null"], [3, 4, "2"], [5, 6, "4"]]),
        ),
    ] {
        let mut graph = every_ms(json!({
            "a": {"kind": "plus", "inputs": {"x": a}},
            "b": {"kind": "plus", "inputs": {"x": b}},
            "told": {"kind": "told", "inputs": {"x": told}}
        }));
        if swap {
            graph.connections.swap(0, 1);
        }
        for _ in 0..2 {
            let seen = play(&mut live(&graph), &["a.y", "b.y", "told.was"]);
            assert_eq!(seen, *expected, "{a} {b} {told} {swap}");
            graph.nodes.reverse();
        }
    }
}

#[test]
fn a_loop_closes_at_the_edge_of_a_group_and_on_a_channel() {
    for (into, out, expected) in [
        ("", "", json!([[1, 2, "1"], [3, 4, "3"], [5, 6, "5"]])),
        ("~", "", json!([[2, 1, "null"], [4, 3, "2"], [6, 5, "4"]])),
        ("", "~", json!([[1, 2, "1"], [3, 4, "3"], [5, 6, "5"]])),
    ] {
        let graph = every_ms(json!({
            "g": {
                "name": "G", "inputs": {"in": format!("{into}a.y")}, "outputs": {"out": "b.y"},
                "nodes": {
                    "b": {"kind": "plus", "inputs": {"x": "in.in"}},
                    "told": {"kind": "told", "inputs": {"x": "in.in"}}
                }
            },
            "a": {"kind": "plus", "inputs": {"x": format!("{out}g.out")}}
        }));
        assert_eq!(
            play(&mut live(&graph), &["a.y", "b.y", "told.was"]),
            expected,
            "{into}, {out}"
        );
    }
    for (into, expected) in [
        ("", json!([[1, null, "1"], [2, 1, "2"], [3, 2, "3"]])),
        ("~", json!([[1, null, "null"], [2, 1, "1"], [3, 2, "2"]])),
    ] {
        let graph = every_ms(json!({
            "send": {"kind": gemma::TRANSMITTER, "settings": {"transmits": "channel:Air"}, "inputs": {"value": format!("{into}a.y")}},
            "a": {"kind": "plus", "inputs": {"x": "hear.value"}},
            "hear": {"kind": gemma::RECEIVER, "settings": {"receives": "channel:Air"}},
            "too": {"kind": gemma::RECEIVER, "settings": {"receives": "channel:Air"}},
            "told": {"kind": "told", "inputs": {"x": "too.value"}}
        }));
        assert_eq!(
            play(&mut live(&graph), &["a.y", "hear.value", "told.was"]),
            expected,
            "{into}"
        );
    }
}

#[test]
fn items_of_a_list_go_round_a_loop_each_with_its_own_memory() {
    let nodes = json!({
        "list": {"kind": "list", "settings": {"list": [1, 2, null, 4]}},
        "adds": {"kind": "adds", "inputs": {"step": "list.list", "x": "adds.y"}},
        "told": {"kind": "told", "inputs": {"x": "~adds.y"}}
    });
    let graph = every_ms(nodes);
    let seen = play(&mut live(&graph), &["adds.y", "adds.runs"]);
    let round = |n: i32| json!([[n, 2 * n, 0, 4 * n], [n, n, n.min(2), n]]);
    assert_eq!(seen, json!([round(1), round(2), round(3)]));
}

#[test]
fn a_ring_of_channels_starts_at_the_same_card_in_any_order_of_the_file() {
    let nodes = json!({
        "a": {"kind": "plus", "inputs": {"x": "hear-a.value"}},
        "send-a": {"kind": gemma::TRANSMITTER, "settings": {"transmits": "channel:One"}, "inputs": {"value": "a.y"}},
        "hear-a": {"kind": gemma::RECEIVER, "settings": {"receives": "channel:Two"}},
        "b": {"kind": "plus", "inputs": {"x": "hear-b.value"}},
        "send-b": {"kind": gemma::TRANSMITTER, "settings": {"transmits": "channel:Two"}, "inputs": {"value": "b.y"}},
        "hear-b": {"kind": gemma::RECEIVER, "settings": {"receives": "channel:One"}}
    });
    let mut graph = every_ms(nodes);
    for _ in 0..2 {
        let seen = play(&mut live(&graph), &["a.y", "b.y"]);
        assert_eq!(seen, json!([[1, 1], [2, 3], [4, 5]]));
        graph.nodes.reverse();
    }
}

#[test]
fn an_item_that_is_new_in_a_loop_starts_with_nothing_and_the_others_go_on() {
    for (cables, list, expected) in [
        (
            ["adds.y", "~same.y"],
            json!([[1, 2, 3], [10]]),
            json!([
                [[[4, 8, 3], [40]], 0],
                [[[5, 10, 6], [50]], 0],
                [[[6, 12, 9], [60]], 0]
            ]),
        ),
        (
            ["~adds.y", "same.y"],
            json!([[1, 2, 3], [10, 20]]),
            json!([
                [[null, [40, 80]], 1],
                [[[1, 2, 3], [50, 100]], 0],
                [[[2, 4, 6], [60, 120]], 0]
            ]),
        ),
    ] {
        let of = |list: Value| {
            let nodes = json!({
                "rows": {"kind": "rows", "settings": {"list": list}},
                "adds": {"kind": "adds", "inputs": {"step": "rows.list", "x": cables[1]}},
                "same": {"kind": "same", "inputs": {"x": cables[0]}}
            });
            every_ms(nodes)
        };
        let mut live = live(&of(json!([[1, 2], [10, 20]])));
        play(&mut live, &["adds.y"]);
        live.update(&of(list)).unwrap();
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
    let nodes = json!({
        "slow": {"kind": "slow", "inputs": {"x": "b.y"}},
        "a": {"kind": "plus", "inputs": {"x": "slow.y"}},
        "b": {"kind": "plus", "inputs": {"x": "~slow.y"}}
    });
    let mut live = live(&every_ms(nodes));
    let ids = ["a", "b"].map(String::from);
    let mut seen = vec![];
    for tick in 0..3 {
        live.step().unwrap();
        live.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        seen.push(json!([live.results()["a"]["y"], live.results()["b"]["y"]]));
    }
    assert_eq!(json!(seen), json!([[3, 1], [5, 3], [7, 5]]));
}
