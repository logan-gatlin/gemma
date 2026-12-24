mod common;
use common::library_node;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};

async fn read(text: &str, config: Value, picks: Value) -> Result<Values, String> {
    let mut engine = Engine::new().unwrap();
    for kind in ["text", "parse", "pick"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let graph: Graph = serde_json::from_value(json!({
        "nodes": [
            {"id": "text", "kind": "text", "config": {"text": text}},
            {"id": "parse", "kind": "parse", "config": config},
            {"id": "pick", "kind": "pick", "config": {"picks": picks}},
        ],
        "connections": [
            {"from": {"node": "text", "port": "text"}, "to": {"node": "parse", "port": "text"}},
            {"from": {"node": "parse", "port": "data"}, "to": {"node": "pick", "port": "data"}},
        ],
    }))
    .unwrap();
    let mut results = engine
        .compile(&graph)
        .unwrap()
        .run()
        .map_err(|error| error.to_string())?;
    let mut values = results.remove("pick").unwrap();
    values.extend(results.remove("parse").unwrap());
    Ok(values)
}

#[tokio::test]
async fn parse_reads_each_form_and_names_the_line_that_is_wrong() {
    for (text, data) in [
        (
            r#"{"a": [1, null], "b": "x"}"#,
            json!({"a": [1, null], "b": "x"}),
        ),
        ("", json!(null)),
        (
            "city,zip,price,ok,\nOslo,007,1.5,true,\n\"a, \"\"b\"\"\",012,,false,2",
            json!([
                {"city": "Oslo", "zip": "007", "price": 1.5, "ok": true, "Column 4": null},
                {"city": "a, \"b\"", "zip": "012", "price": null, "ok": false, "Column 4": 2},
            ]),
        ),
        (
            "1;2,5\n3;4",
            json!([{"Column 0": 1, "Column 1": 2.5}, {"Column 0": 3, "Column 1": 4}]),
        ),
        (
            "<!-- x --><r v='1'><i n='a'>5 &amp; 6</i><i><![CDATA[<b>]]></i><t/></r>",
            json!({"v": 1, "i": [{"n": "a", "text": "5 & 6"}, {"n": null, "text": "<b>"}], "t": null}),
        ),
    ] {
        let values = read(text, json!({}), json!([])).await.unwrap();
        assert_eq!(values["data"], data, "{text}");
    }
    for (text, sentence) in [
        (
            "{\n\"a\": 1\n\"b\": 2}",
            "Line 3: a comma is missing before \"b\".",
        ),
        ("[1,\n2", "Line 2: the [ of line 1 is never closed."),
        (
            "a,b\n1,\"2",
            "Line 2: the quote \" that opens here is never closed.",
        ),
        ("<a>\n<b></a>", "Line 2: </a> closes the <b> of line 2."),
        ("Hello", "This text is neither JSON nor CSV nor XML."),
    ] {
        let error = read(text, json!({}), json!([])).await.unwrap_err();
        assert!(error.contains(sentence), "{text}: {error}");
    }
}

#[tokio::test]
async fn pick_gives_a_list_for_each_list_on_the_way() {
    let pick = |port: &str, path: Value, kind: &str, lists: u8| json!({"port": port, "path": path, "type": kind, "lists": lists});
    let text = r#"{"name": 5, "rows": [{"t": 1, "at": [2, 3]}, {"t": "x"}, {"at": [4], "in": [{"n": 1}, {"n": 2}]}]}"#;
    let picks = json!([
        pick("name", json!(["name"]), "string", 0),
        pick("t", json!(["rows", true, "t"]), "number", 0),
        pick("at", json!(["rows", true, "at"]), "number", 1),
        pick("second", json!(["rows", true, "at", 1]), "number", 0),
        pick("n", json!(["rows", true, "in", true, "n"]), "number", 0),
        pick("gone", json!(["old", "name"]), "any", 0),
    ]);
    let values = read(text, json!({}), picks).await.unwrap();
    for (port, value) in [
        ("name", json!(null)),
        ("t", json!([1, null, null])),
        ("at", json!([[2, 3], null, [4]])),
        ("second", json!([3, null, null])),
        ("n", json!([null, null, [1, 2]])),
        ("gone", json!(null)),
    ] {
        assert_eq!(values[port], value, "{port}");
    }
}
