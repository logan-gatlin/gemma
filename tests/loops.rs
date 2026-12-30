use crate::common::every_ms;
use crate::fixture::Fixture;
use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::time::Duration;

const NODES: [(&str, &str); 8] = [
    (
        "plus",
        "export default class { static test = 'in x:number; out y:number'; execute(rows) { return rows.map(({ x }) => ({ y: (x ?? 0) + 1 })); } }",
    ),
    (
        "told",
        "export default class { static test = 'in x:number; out was:string'; execute(rows) { return rows.map(({ x }) => ({ was: String(x) })); } }",
    ),
    (
        "adds",
        "export default class {
        static test = 'in x:number step:number; out y:number';
        execute(rows) { return rows.map(({ x, step }) => ({ y: (x ?? 0) + (step ?? 0) })); }
    }",
    ),
    (
        "list",
        "export default class { list = []; static test = 'fields list:number[]; in list before:number[]; out list:number'; execute([{ list }]) { return list.map(list => ({ list })); } }",
    ),
    (
        "same",
        "export default class { static test = 'in x:number; out y:number'; execute(rows) { return rows.map(({ x }) => ({ y: x })); } }",
    ),
    (
        "slow",
        "export default class { static test = 'in x:number; out y:number'; async execute([{ x }]) { return [{ y: (x ?? 0) + 1 }]; } }",
    ),
    (
        gemma::TRANSMITTER,
        "import { write } from '@gemma/core'; export default class { transmits = ''; static test = 'fields transmits:string; in transmits value:unknown'; execute([{ transmits, value }]) { write(transmits, value); return [{}]; } }",
    ),
    (
        gemma::RECEIVER,
        "import { read } from '@gemma/core'; export default class { receives = ''; static test = 'fields receives:string; in receives; out value:unknown'; execute(rows) { return rows.map(({ receives }) => ({ value: read(receives) })); } }",
    ),
];

fn live(graph: &Graph) -> LiveGraph {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in NODES {
        engine.fixture(kind, source).unwrap();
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
        let read = ports.iter().map(|(node, port)| {
            let column = &results[*node][*port];
            if column.as_array().is_some_and(|items| items.len() == 1) {
                &column[0]
            } else {
                column
            }
        });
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
            "send": {"kind": gemma::TRANSMITTER, "values": {"transmits": "channel:Air"}, "inputs": {"value": format!("{into}a.y")}},
            "a": {"kind": "plus", "inputs": {"x": "hear.value"}},
            "hear": {"kind": gemma::RECEIVER, "values": {"receives": "channel:Air"}},
            "too": {"kind": gemma::RECEIVER, "values": {"receives": "channel:Air"}},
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
fn items_of_a_list_go_round_a_loop_in_step() {
    let nodes = json!({
        "list": {"kind": "list", "values": {"list": [1, 2, null, 4]}},
        "adds": {"kind": "adds", "inputs": {"step": "list.list", "x": "adds.y"}},
        "told": {"kind": "told", "inputs": {"x": "~adds.y"}},
        "single": {"kind": "list", "values": {"list": [1]}, "inputs": {"before": "more.y"}},
        "more": {"kind": "adds", "inputs": {"x": "list.list", "step": "~single.list"}}
    });
    let graph = every_ms(nodes);
    let seen = play(&mut live(&graph), &["adds.y", "more.y"]);
    let round = |n: i32| {
        let add = i32::from(n > 1);
        json!([[n, 2 * n, 0, 4 * n], [1 + add, 2 + add, add, 4 + add]])
    };
    assert_eq!(seen, json!([round(1), round(2), round(3)]));
}

#[test]
fn a_ring_of_channels_starts_at_the_same_card_in_any_order_of_the_file() {
    let nodes = json!({
        "a": {"kind": "plus", "inputs": {"x": "hear-a.value"}},
        "send-a": {"kind": gemma::TRANSMITTER, "values": {"transmits": "channel:One"}, "inputs": {"value": "a.y"}},
        "hear-a": {"kind": gemma::RECEIVER, "values": {"receives": "channel:Two"}},
        "b": {"kind": "plus", "inputs": {"x": "hear-b.value"}},
        "send-b": {"kind": gemma::TRANSMITTER, "values": {"transmits": "channel:Two"}, "inputs": {"value": "b.y"}},
        "hear-b": {"kind": gemma::RECEIVER, "values": {"receives": "channel:One"}}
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
    for (cables, expected) in [
        (
            ["adds.y", "~same.y"],
            json!([[[4, 8, 3], 0], [[5, 10, 6], 0], [[6, 12, 9], 0]]),
        ),
        (
            ["~adds.y", "same.y"],
            json!([[null, 1], [[1, 2, 3], 0], [[2, 4, 6], 0]]),
        ),
    ] {
        let of = |list: Value| {
            let nodes = json!({
                "rows": {"kind": "list", "values": {"list": list}},
                "adds": {"kind": "adds", "inputs": {"step": "rows.list", "x": cables[1]}},
                "same": {"kind": "same", "inputs": {"x": cables[0]}}
            });
            every_ms(nodes)
        };
        let mut live = live(&of(json!([1, 2])));
        play(&mut live, &["adds.y"]);
        live.update(&of(json!([1, 2, 3]))).unwrap();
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
        seen.push(json!([
            live.results()["a"]["y"][0],
            live.results()["b"]["y"][0]
        ]));
    }
    assert_eq!(json!(seen), json!([[3, 1], [5, 3], [7, 5]]));
}
