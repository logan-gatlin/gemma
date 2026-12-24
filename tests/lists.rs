use crate::common::library_node;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use std::collections::BTreeMap;

async fn run(kind: &str, config: Value, inputs: &[(&str, &str, Value)]) -> Values {
    let mut engine = Engine::new().unwrap();
    engine.register("node", library_node(kind)).await.unwrap();
    let mut nodes = vec![json!({"id": "node", "kind": "node", "config": config})];
    let mut wires = vec![];
    for (port, shape, value) in inputs {
        let source = format!(
            "export default {{ outputs: {{ value: array({shape}) }}, execute: () => ({{ value: withGaps({value}) }}) }}"
        );
        engine.register(port, source).await.unwrap();
        nodes.push(json!({"id": port, "kind": port}));
        wires.push(
            json!({"from": {"node": port, "port": "value"}, "to": {"node": "node", "port": port}}),
        );
    }
    let graph: Graph =
        serde_json::from_value(json!({"nodes": nodes, "connections": wires})).unwrap();
    let mut results: BTreeMap<String, Values> = engine.compile(&graph).unwrap().run().unwrap();
    results.remove("node").unwrap()
}

#[tokio::test]
async fn item_counts_from_zero_and_gives_nothing_beyond_the_ends() {
    let positions = json!([0, 1.9, 2, -1, null]);
    let list = ("list", "string()", json!(["a", "b"]));
    let found = run(
        "item",
        json!({}),
        &[list, ("position", "number()", positions)],
    )
    .await;
    assert_eq!(found["item"], json!(["a", "b", null, null, null]));
}

#[tokio::test]
async fn item_picks_a_number_from_a_vector_and_a_thing_from_a_list() {
    let mut engine = Engine::new().unwrap();
    engine.register("item", library_node("item")).await.unwrap();
    let mut nodes = vec![json!({"id": "free", "kind": "item"})];
    let mut wires = vec![];
    let cases = [
        (
            "place",
            "vector(3)",
            "[7, 8, 9]",
            1,
            json!("number"),
            json!(8),
        ),
        (
            "tint",
            "color(3)",
            "[1, 0.5, 0]",
            0,
            json!("number"),
            json!(1),
        ),
        (
            "places",
            "array(vector(3))",
            "[[7, 8, 9], [4, 5, 6]]",
            1,
            json!({"items": "number", "length": 3, "vector": true}),
            json!([4, 5, 6]),
        ),
        (
            "alone",
            "array(vector(3), 1)",
            "[[7, 8, 9]]",
            0,
            json!({"items": "number", "length": 3, "vector": true}),
            json!([7, 8, 9]),
        ),
        (
            "word",
            "string()",
            "'abc'",
            0,
            json!("string"),
            json!("abc"),
        ),
        ("loose", "any()", "[7, 8, 9]", 2, json!("any"), json!(9)),
    ];
    for (id, shape, value, position, ..) in &cases {
        let source = format!(
            "export default {{ outputs: {{ value: {shape} }}, execute: () => ({{ value: {value} }}) }}"
        );
        engine.register(id, source).await.unwrap();
        let item = format!("item-{id}");
        nodes.push(json!({"id": id, "kind": id}));
        nodes.push(json!({"id": item, "kind": "item", "config": {"position": position}}));
        wires.push(
            json!({"from": {"node": id, "port": "value"}, "to": {"node": item, "port": "list"}}),
        );
    }
    let graph: Graph =
        serde_json::from_value(json!({"nodes": nodes, "connections": wires})).unwrap();
    let mut plan = engine.compile(&graph).unwrap();
    let shape = |id: &str| serde_json::to_value(&plan.interfaces()[id].outputs["item"]).unwrap();
    assert_eq!(shape("free"), "any");
    for (id, .., wanted, _) in &cases {
        assert_eq!(shape(&format!("item-{id}")), *wanted, "{id}");
    }
    let results = plan.run().unwrap();
    for (id, .., wanted) in &cases {
        assert_eq!(results[&format!("item-{id}")]["item"], *wanted, "{id}");
    }
}

#[tokio::test]
async fn sort_keeps_equal_keys_in_place_and_puts_empty_ones_last() {
    let list = ("list", "string()", json!(["a", "b", "c", "d", "e"]));
    let given = [list, ("by", "number()", json!([2, null, 1, 2, 1]))];
    let rising = run("sort", json!({}), &given).await;
    assert_eq!(rising["list"], json!(["c", "e", "a", "d", "b"]));
    let falling = run("sort", json!({"way": "Falling"}), &given).await;
    assert_eq!(falling["order"], json!([0, 3, 2, 4, 1]));
    let texts = ("list", "string()", json!(["Take 10", "take 2", "Apple"]));
    let found = run("sort", json!({}), &[texts]).await;
    assert_eq!(found["order"], json!([2, 1, 0]));
}

#[tokio::test]
async fn filter_drops_what_is_empty_or_not_marked() {
    let list = ("list", "number()", json!([1, null, 3, 4]));
    let found = run("filter", json!({}), std::slice::from_ref(&list)).await;
    assert_eq!(found["list"], json!([1, 3, 4]));
    let keep = ("keep", "boolean()", json!([true, true, null, true]));
    let found = run("filter", json!({}), &[list, keep]).await;
    assert_eq!(found["list"], json!([1, 4]));
}

#[tokio::test]
async fn total_skips_empty_places_and_takes_vectors_apart() {
    let list = [("list", "number()", json!([3, null, 1, 5]))];
    for (way, value, running) in [
        ("Sum", 9, json!([3, null, 4, 9])),
        ("Mean", 3, json!([3, null, 2, 3])),
        ("Min", 1, json!([3, null, 1, 1])),
        ("Max", 5, json!([3, null, 3, 5])),
        ("Count", 3, json!([1, null, 2, 3])),
    ] {
        let found = run("total", json!({"way": way}), &list).await;
        assert_eq!(
            (&found["value"], &found["running"]),
            (&json!(value), &running)
        );
    }
    let points = [("list", "vector(2)", json!([[0, 4], [2, 6]]))];
    let found = run("total", json!({"way": "Mean"}), &points).await;
    assert_eq!(found["value"], json!([1, 5]));
}

#[tokio::test]
async fn chain_joins_lists_and_opens_lists_of_lists() {
    let nested = json!([["a"], [], null, ["b"]]);
    let nested = ("list0", "array(string())", nested);
    let found = run(
        "chain",
        json!({}),
        &[nested, ("list1", "string()", json!(["c"]))],
    )
    .await;
    assert_eq!(found["value"], json!(["a", "b", "c"]));
    let points = ("list0", "vector(2)", json!([[0, 4], [2, 6]]));
    let found = run("chain", json!({}), &[points]).await;
    assert_eq!(found["value"], json!([[0, 4], [2, 6]]));
}

#[tokio::test]
async fn text_writes_values_the_way_each_place_asks_and_is_split_at_a_mark() {
    let numbers = ("n", "number()", json!([12.5, -0.001, 0.1 + 0.2, null]));
    let words = json!({"text": "{n} {n:00.0} {open} {\"n\": 1}"});
    let found = run("text", words, &[numbers]).await;
    let rest = "{open} {\"n\": 1}";
    let lines = ["12.5 12.5", "-0.001 00.0", "0.3 00.3"].map(|line| format!("{line} {rest}"));
    assert_eq!(found["text"], json!([lines[0], lines[1], lines[2], null]));
    let texts = ("text", "string()", json!(["a, b,,c ", "", null]));
    let found = run("split-text", json!({"at": "Mark"}), &[texts]).await;
    assert_eq!(found["parts"], json!([["a", "b", "", "c"], [], null]));
}
