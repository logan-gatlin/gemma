use crate::{common::library_node, patience::until, shown};
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
};

async fn reader(kind: &str) -> Engine {
    let mut engine = Engine::new().unwrap();
    for kind in ["fixed", kind] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    engine
}

fn read(
    engine: &mut Engine,
    kind: &str,
    port: &str,
    value: Value,
    config: Value,
) -> Result<Values, String> {
    let graph: Graph = serde_json::from_value(json!({
        "nodes": [
            {"id": "source", "kind": "fixed", "config": {"value": value}},
            {"id": "node", "kind": kind, "config": config},
        ],
        "connections": [{"from": {"node": "source", "port": "value"}, "to": {"node": "node", "port": port}}],
    }))
    .unwrap();
    let mut results = engine
        .compile(&graph)
        .unwrap()
        .run()
        .map_err(|error| error.to_string())?;
    Ok(results.remove("node").unwrap())
}

#[tokio::test]
async fn parse_reads_each_form_and_names_the_line_that_is_wrong() {
    let mut engine = reader("parse").await;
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
            "1;2,5;#F00\n3;4;#00FF0000",
            json!([
                {"Column 0": 1, "Column 1": 2.5, "Column 2": [1, 0, 0, 1]},
                {"Column 0": 3, "Column 1": 4, "Column 2": [0, 1, 0, 0]},
            ]),
        ),
        (
            "<!-- x --><r v='1'><i n='a'>5 &amp; 6</i><i><![CDATA[<b>]]></i><t/></r>",
            json!({"v": 1, "i": [{"n": "a", "text": "5 & 6"}, {"n": null, "text": "<b>"}], "t": null}),
        ),
    ] {
        let values = read(&mut engine, "parse", "text", json!(text), json!({})).unwrap();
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
        ("Hello", "This text is neither JSON nor CSV nor XML"),
    ] {
        let error = read(&mut engine, "parse", "text", json!(text), json!({})).unwrap_err();
        assert!(error.contains(sentence), "{text}: {error}");
    }
}

#[tokio::test]
async fn pick_gives_a_list_for_each_list_on_the_way() {
    let pick = |port: &str, path: Value, kind: &str, lists: u8| json!({"port": port, "path": path, "type": kind, "lists": lists});
    let data = json!({"name": 5, "rows": [{"t": 1, "at": [2, 3], "ink": "red"}, {"t": "x", "ink": [1, 0, 0.5]}, {"at": [4], "in": [{"n": 1}, {"n": 2}]}]});
    let whole = data.clone();
    let picks = json!([
        pick("name", json!(["name"]), "string", 0),
        pick("t", json!(["rows", true, "t"]), "number", 0),
        pick("at", json!(["rows", true, "at"]), "number", 1),
        pick("second", json!(["rows", true, "at", 1]), "number", 0),
        pick("n", json!(["rows", true, "in", true, "n"]), "number", 0),
        pick("gone", json!(["old", "name"]), "any", 0),
        pick("ink", json!(["rows", true, "ink"]), "color", 0),
        pick("everything", json!([]), "any", 0),
    ]);
    let values = read(
        &mut reader("pick").await,
        "pick",
        "data",
        data,
        json!({"picks": picks}),
    )
    .unwrap();
    for (port, value) in [
        ("name", json!(null)),
        ("t", json!([1, null, null])),
        ("at", json!([[2, 3], null, [4]])),
        ("second", json!([3, null, null])),
        ("n", json!([null, null, [1, 2]])),
        ("gone", json!(null)),
        ("ink", json!([null, [1, 0, 0.5], null])),
        ("everything", whole),
    ] {
        assert_eq!(values[port], value, "{port}");
    }
}

#[tokio::test]
async fn load_asks_again_only_for_what_changed_and_keeps_the_last_text() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", server.local_addr().unwrap());
    let (tell, asked) = mpsc::channel();
    std::thread::spawn(move || {
        for answer in [
            "200 OK\r\netag: \"1\"\r\ncontent-length: 3\r\n\r\none",
            "304 Not Modified\r\n\r\n",
            "503 Busy\r\ncontent-length: 4\r\n\r\nlate",
        ] {
            let mut client = server.accept().unwrap().0;
            let mut head = vec![];
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                client.read_exact(&mut byte).unwrap();
                head.extend(byte);
            }
            let head = String::from_utf8(head).unwrap().to_lowercase();
            write!(client, "HTTP/1.1 {answer}").unwrap();
            tell.send(head.contains("if-none-match: \"1\"")).unwrap();
        }
    });
    let gone = format!("http://127.0.0.1:9/{}", std::process::id());
    let texts = dirs::cache_dir().unwrap().join("gemma/texts");
    let last = |source: &str| {
        let name = Sha256::digest(source);
        texts.join(
            name.iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        )
    };
    std::fs::create_dir_all(&texts).unwrap();
    std::fs::write(last(&gone), "before").unwrap();
    let mut engine = Engine::new().unwrap();
    engine.register("load", library_node("load")).await.unwrap();
    let graph: Graph = serde_json::from_value(json!({"nodes": [
        {"id": "load", "kind": "load", "config": {"file": address, "every": 1}},
        {"id": "gone", "kind": "load", "config": {"file": gone}},
    ]}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut requests = vec![];
    until(|| {
        live.step().unwrap();
        requests.extend(asked.try_iter());
        let shown = shown::look(&mut live, &["load".into()], None);
        let card = shown.displays["load"].to_string();
        if card.contains("(503)") {
            Ok(())
        } else {
            Err(card)
        }
    });
    assert_eq!(requests, [false, true, true]);
    until(|| {
        live.step().unwrap();
        live.refresh(&["load".into(), "gone".into()]).unwrap();
        !live.results()["gone"]["text"].is_null()
    });
    assert_eq!(live.results()["load"]["text"], "one");
    assert_eq!(live.results()["gone"]["text"], "before");
    let shown = shown::look(&mut live, &["gone".into()], None);
    let card = shown.displays["gone"].to_string();
    assert!(card.contains("does not answer"), "{card}");
    assert_eq!(std::fs::read_to_string(last(&address)).unwrap(), "one");
    for source in [&address, &gone] {
        std::fs::remove_file(last(source)).unwrap();
    }
    assert!(live.errors().is_empty());
}

#[tokio::test]
async fn a_table_names_what_every_column_holds_and_mixes_a_color_in_its_cell() {
    let columns = [
        (["#f80", "", "#336699"], json!("color 3")),
        (["#f80", "", "#33669980"], json!("color 4")),
        (["#f80", "", "ruby"], json!("any")),
        (["1", "", "2,5"], json!("number")),
        (["true", "", "False"], json!("boolean")),
        (["Oslo", "", "Rome"], json!("string")),
        (["", "", ""], json!("any")),
    ];
    let rows: Vec<Vec<_>> = (0..3)
        .map(|i| columns.iter().map(|(cells, _)| cells[i]).collect())
        .collect();
    let mut engine = Engine::new().unwrap();
    let table = library_node("table");
    engine.register("table", table).await.unwrap();
    let node = json!({"id": "t", "kind": "table", "config": {"table": {"names": vec![""; 7], "rows": rows}}});
    let graph = serde_json::from_value(json!({"nodes": [node]})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["t".into()]).unwrap();
    let shape = serde_json::to_value(&live.interfaces()["t"].outputs["data"]).unwrap();
    for (k, (_, wanted)) in columns.iter().enumerate() {
        let shape = &shape["items"]["fields"][format!("Column {k}")];
        let shape = if shape["union"][1] == json!({"literal": null}) {
            &shape["union"][0]
        } else {
            shape
        };
        let told = if shape["name"] == "color" {
            json!(format!("color {}", shape["length"]))
        } else {
            shape.clone()
        };
        assert_eq!(told, *wanted, "column {k}");
    }
    let half = 128. / 255.;
    let orange = 136. / 255.;
    let data = &live.results()["t"]["data"];
    assert_eq!(
        data[0],
        json!({"Column 0": [1, orange, 0], "Column 1": [1, orange, 0, 1], "Column 2": "#f80", "Column 3": 1, "Column 4": true, "Column 5": "Oslo", "Column 6": null})
    );
    assert_eq!(data[2]["Column 1"], json!([0.2, 0.4, 0.6, half]));
    assert_eq!(data[2]["Column 3"], 2.5);

    let mut mix = |at: [usize; 2], part: &str, x: f64| {
        let event = json!({"gesture": "drag", "begin": true, "x": x, "y": 0, "data": {"at": at, "part": part}});
        let patch = live.ui_action("t", "mix", &event).unwrap();
        patch["table"]["rows"][at[0]][at[1]].clone()
    };
    assert_eq!(mix([0, 0], "opacity", 0.), "#FF880000");
    assert_eq!(mix([0, 1], "opacity", 1000.), "#FF8800");
    assert_eq!(mix([3, 6], "opacity", 0.), "#FFFFFF00");

    let mut presenter = gemma::Presenter::default();
    for key in [None, Some("color 0 0"), None] {
        presenter.popup = key.map_or(Value::Null, |key| json!({"node": "t", "key": key}));
        let draw = live.prepare_preview(&["t".into()], None, false, None);
        let card = &draw(&mut presenter).unwrap().displays["t"];
        assert_eq!(card["error"], Value::Null);
        assert_eq!(card["popup"]["surface"].is_object(), key.is_some());
    }
}

async fn pasted(kind: &str, blocks: &[(&str, &str)], port: &str) -> Value {
    let engine = reader(kind).await;
    let nodes = json!({"nodes": [{"id": "node", "kind": kind}]});
    let mut graph: Graph = serde_json::from_value(nodes).unwrap();
    let mut live = engine.live(&graph).unwrap();
    for (path, text) in blocks {
        let event = json!({"gesture": "paste", "begin": true, "path": path, "text": text});
        let patch = live.ui_action("node", "fill", &event).unwrap();
        graph.nodes[0].config.extend(patch);
        live.update(&graph).unwrap();
    }
    live.refresh(&["node".into()]).unwrap();
    assert!(live.errors().is_empty());
    json!(live.results()["node"][port])
}

#[tokio::test]
async fn a_table_takes_a_block_of_cells() {
    let blocks = [
        ("/names/1", "size\tok\na\t1,5\tTRUE\n\"b\nc\"\t2"),
        ("/rows/2/0", "1,234"),
    ];
    let rows = json!([
        {"Name": null, "size": "a", "ok": 1.5, "Column 3": true},
        {"Name": null, "size": "b\nc", "ok": 2, "Column 3": null},
        {"Name": "1,234", "size": null, "ok": null, "Column 3": null},
    ]);
    assert_eq!(pasted("table", &blocks, "data").await, rows);
}

#[tokio::test]
async fn a_record_takes_a_block_of_cells() {
    let blocks = [("/0/name", "city\t1,5\nfile\tgone\ncity")];
    let record = json!({"city": 1.5, "file": "gone", "city 1": null});
    assert_eq!(pasted("record", &blocks, "record").await, record);
}

#[tokio::test]
async fn a_number_in_a_table_is_dragged_and_a_row_moves() {
    let engine = reader("table").await;
    let config = json!({"table": {"names": [""], "rows": [["1,5"], ["x"], ["7"]]}});
    let nodes = json!({"nodes": [{"id": "node", "kind": "table", "config": config}]});
    let mut live = engine
        .live(&serde_json::from_value(nodes).unwrap())
        .unwrap();
    let mut act = |name: &str, event| live.ui_action("node", name, &event).unwrap();
    let drag = json!({"gesture": "drag", "begin": true, "binding": "table", "path": "/rows/0/0", "rules": {"words": true}, "pixels": 6, "room": 90, "fine": 1});
    let rows = act("fill", drag)["table"]["rows"].clone();
    assert_eq!(rows, json!([["1,8"], ["x"], ["7"]]));
    act("move", json!({"gesture": "drag", "begin": true, "data": 0}));
    let away = json!({"gesture": "drag", "dy": 47, "data": 0});
    let rows = act("move", away)["table"]["rows"].clone();
    assert_eq!(rows, json!([["x"], ["7"], ["1,5"]]));
}
