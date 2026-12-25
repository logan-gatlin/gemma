use crate::{common::library_node, patience::until, shown};
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::mpsc,
};

async fn reader() -> Engine {
    let mut engine = Engine::new().unwrap();
    for kind in ["text", "parse", "pick"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    engine
}

fn read(engine: &mut Engine, text: &str, picks: Value) -> Result<Values, String> {
    let graph: Graph = serde_json::from_value(json!({
        "nodes": [
            {"id": "text", "kind": "text", "config": {"text": text}},
            {"id": "parse", "kind": "parse"},
            {"id": "pick", "kind": "pick", "config": {"picks": picks}},
        ],
        "connections": [
            {"from": {"node": "text", "port": "text"}, "to": {"node": "parse", "port": "text"}},
            {"from": {"node": "parse", "port": "data"}, "to": {"node": "pick", "port": "data"}},
        ],
    }))
    .unwrap();
    let mut plan = engine.compile(&graph).unwrap();
    let mut results = plan.run().map_err(|error| error.to_string())?;
    let mut values = results.remove("pick").unwrap();
    values.extend(results.remove("parse").unwrap());
    Ok(values)
}

#[tokio::test]
async fn parse_reads_each_form_and_names_the_line_that_is_wrong() {
    let mut engine = reader().await;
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
        let values = read(&mut engine, text, json!([])).unwrap();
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
        let error = read(&mut engine, text, json!([])).unwrap_err();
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
    let values = read(&mut reader().await, text, picks).unwrap();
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

#[tokio::test]
async fn load_keeps_the_last_text_folder_sorts_by_numbers_table_and_record_take_a_block() {
    let place = tempfile::tempdir().unwrap();
    for file in ["b10.PNG", "b2.png", ".b3.png", "a.txt"] {
        std::fs::write(place.path().join(file), "").unwrap();
    }
    std::fs::create_dir(place.path().join("c.png")).unwrap();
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
    for kind in ["load", "folder", "table", "record"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({"nodes": [
        {"id": "table", "kind": "table"},
        {"id": "record", "kind": "record"},
        {"id": "load", "kind": "load", "config": {"from": address, "every": 1}},
        {"id": "gone", "kind": "load", "config": {"from": gone}},
        {"id": "folder", "kind": "folder", "config": {"folder": place.path(), "kind": "Images"}},
    ], "connections": [
        {"from": {"node": "folder", "port": "files"}, "to": {"node": "record", "port": "field1"}},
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
        live.refresh(&["load".into(), "gone".into(), "folder".into()])
            .unwrap();
        !live.results()["folder"]["files"].is_null()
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
    let found = &live.results()["folder"];
    let whole = |name| place.path().join(name);
    let files = json!([whole("b2.png"), whole("b10.PNG")]);
    assert_eq!(
        json!(found),
        json!({"files": files, "folders": [whole("c.png")]})
    );
    for (node, path, text) in [
        (0, "/names/1", "size\tok\na\t1,5\tTRUE\n\"b\nc\"\t2"),
        (0, "/rows/2/0", "1,234"),
        (1, "/0/name", "city\t1,5\nfile\tgone\ncity"),
    ] {
        let event = json!({"gesture": "paste", "begin": true, "path": path, "text": text});
        let patch = live.ui_action(&graph.nodes[node].id, "fill", &event);
        graph.nodes[node].config.extend(patch.unwrap());
        live.update(&graph).unwrap();
    }
    live.refresh(&["table".into(), "record".into()]).unwrap();
    assert_eq!(
        json!(live.results()["table"]["data"]),
        json!([
            {"Name": null, "size": "a", "ok": 1.5, "Column 3": true},
            {"Name": null, "size": "b\nc", "ok": 2, "Column 3": null},
            {"Name": "1,234", "size": null, "ok": null, "Column 3": null},
        ])
    );
    assert_eq!(
        json!(live.results()["record"]["record"]),
        json!([
            {"city": 1.5, "file": whole("b2.png"), "city 1": null},
            {"city": 1.5, "file": whole("b10.PNG"), "city 1": null},
        ])
    );
    assert!(live.errors().is_empty());
}
