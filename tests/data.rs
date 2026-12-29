use crate::{common::library_node, hand::controls, patience::until, shown};
use gemma::{Engine, Graph, LiveGraph, Values};
use gemma_shared::Real as _;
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
    let graph: Graph = serde_json::from_value(json!({"nodes":{
        "source":{"kind":"fixed","settings":{"value":value}},
        "node":{"kind":kind,"inputs":{port:"source.value"},"settings":config}
    }}))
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
        ("a\r1\r\r\"\"\r\n3\n", json!([{"a":1},{"a":null},{"a":3}])),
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
        (
            "a,b\r1,2\r3,\"4",
            "Line 3: the quote \" that opens here is never closed.",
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
        ("ink", json!([null, [1, 0, 0.5, 1], null])),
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
    let mut engine = Engine::new().unwrap();
    engine.register("load", library_node("load")).await.unwrap();
    let graph: Graph = serde_json::from_value(json!({"nodes":{
        "load":{"kind":"load","settings":{"file":address,"every":1}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let start = std::time::Instant::now();
    let mut requests = vec![];
    until(|| {
        live.advance_to(start.elapsed(), 1).unwrap();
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
    live.refresh(&["load".into()]).unwrap();
    assert_eq!(live.results()["load"]["text"], "one");
    drop(live);
    let mut engine = Engine::new().unwrap();
    engine.register("load", library_node("load")).await.unwrap();
    let mut live = engine.live(&graph).unwrap();
    until(|| {
        live.step().unwrap();
        live.refresh(&["load".into()]).unwrap();
        live.results()["load"]["text"] == "one"
    });
    assert!(live.errors().is_empty());
    let key = Sha256::digest(format!("Text from {address}"));
    let path = dirs::cache_dir().unwrap().join("gemma/kept");
    std::fs::remove_file(
        path.join(
            key.iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        ),
    )
    .unwrap();
}

#[tokio::test]
async fn a_table_names_what_every_column_holds_and_mixes_a_color_in_its_cell() {
    let columns = [
        (["#f80", "", "#336699"], json!("color")),
        (["#f80", "", "#33669980"], json!("color")),
        (["#f80", "", "ruby"], json!({"type": "any"})),
        (["1", "", "2,5"], json!({"type": "number"})),
        (["true", "", "False"], json!({"type": "boolean"})),
        (["Oslo", "", "Rome"], json!({"type": "string"})),
        (["", "", ""], json!({"type": "any"})),
    ];
    let rows: Vec<Vec<_>> = (0..3)
        .map(|i| columns.iter().map(|(cells, _)| cells[i]).collect())
        .collect();
    let mut engine = Engine::new().unwrap();
    let table = library_node("table");
    engine.register("table", table).await.unwrap();
    let node =
        json!({"kind": "table", "settings": {"table": {"names": vec![""; 7], "rows": rows}}});
    let mut graph: Graph = serde_json::from_value(json!({"nodes": {"t": node}})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["t".into()]).unwrap();
    let shape = serde_json::to_value(&live.interfaces()["t"].outputs["data"]).unwrap();
    for (k, (_, wanted)) in columns.iter().enumerate() {
        let shape = &shape["items"]["fields"][format!("Column {k}")];
        let first = shape["union"].get(0).unwrap_or(shape);
        let told = first.get("name").unwrap_or(first);
        assert_eq!(told, wanted, "column {k}");
    }
    let half = 128. / 255.;
    let orange = 136. / 255.;
    let data = &live.results()["t"]["data"];
    assert_eq!(
        data[0],
        json!({"Column 0": [1, orange, 0, 1], "Column 1": [1, orange, 0, 1], "Column 2": "#f80", "Column 3": 1, "Column 4": true, "Column 5": "Oslo", "Column 6": null})
    );
    assert_eq!(data[2]["Column 1"], json!([0.2, 0.4, 0.6, half]));
    assert_eq!(data[2]["Column 3"], 2.5);

    let mut presenter = gemma::Presenter::default();
    for key in [None, Some("color 0 0"), None] {
        presenter.popup = key.map_or(Value::Null, |key| json!({"node": "t", "key": key}));
        let draw = live.prepare_preview(&["t".into()], None, false);
        let card = &draw(&mut presenter).unwrap().displays["t"];
        assert_eq!(card["error"], Value::Null);
        assert_eq!(card["popup"]["surface"].is_object(), key.is_some());
    }
    let mut mix = |i: usize, k: usize, control: usize, x: f64, y: f64| {
        presenter.popup = json!({"node": "t", "key": format!("color {i} {k}")});
        let frame = live.prepare_preview(&["t".into()], None, false)(&mut presenter).unwrap();
        let surface = &frame.displays["t"]["popup"]["surface"];
        let name = controls(surface, "drag")[control].0;
        let event = json!({"gesture": "drag", "begin": true, "x": x, "y": y, "dx": 0, "dy": 0});
        let patch = live.ui_action("t", name, &event).unwrap().values;
        graph.nodes[0].config.extend(patch);
        live.update(&graph).unwrap();
        graph.nodes[0].config["table"]["rows"][i][k].clone()
    };
    assert_eq!(mix(0, 0, 2, 0., 0.), "#FF880000");
    assert_eq!(mix(0, 1, 2, 1000., 0.), "#FF8800");
    assert_eq!(mix(3, 0, 0, 94., 94.), "#FFFFFF");
    assert_eq!(mix(3, 0, 2, 0., 0.), "#FFFFFF00");
}

fn edit_cell(live: &mut LiveGraph, path: &str, mut event: Value) -> Values {
    let frame = shown::look(live, &["node".into()], None);
    let (name, field) = controls(&frame.displays["node"], "edit")
        .into_iter()
        .find(|(_, field)| field["path"] == path)
        .unwrap();
    for key in ["binding", "path", "rules"] {
        event[key] = field[key].clone();
    }
    live.ui_action("node", name, &event).unwrap().values
}

async fn pasted(kind: &str, blocks: &[(&str, &str)], port: &str) -> Value {
    let engine = reader(kind).await;
    let nodes = json!({"nodes":{"node":{"kind":kind}}});
    let mut graph: Graph = serde_json::from_value(nodes).unwrap();
    let mut live = engine.live(&graph).unwrap();
    for (path, text) in blocks {
        let event = json!({"gesture": "paste", "begin": true, "text": text});
        let patch = edit_cell(&mut live, path, event);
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
    let nodes = json!({"nodes":{"node":{"kind":"table","settings":config}}});
    let mut live = engine
        .live(&serde_json::from_value(nodes).unwrap())
        .unwrap();
    let drag = json!({"gesture": "drag", "begin": true, "pixels": 6, "room": 90, "fine": 1});
    let patch = edit_cell(&mut live, "/rows/0/0", drag);
    assert_eq!(patch["table"]["rows"], json!([["1,8"], ["x"], ["7"]]));
    let frame = shown::look(&mut live, &["node".into()], None);
    let name = controls(&frame.displays["node"], "drag")[0].0;
    let mut move_row = |dy| {
        let event =
            json!({"gesture": "drag", "begin": dy == 0, "x": 0, "y": dy, "dx": 0, "dy": dy});
        live.ui_action("node", name, &event).unwrap().values
    };
    move_row(0);
    let rows = &move_row(47)["table"]["rows"];
    assert_eq!(*rows, json!([["x"], ["7"], ["1,5"]]));
}

#[tokio::test]
async fn recalling_a_look_never_edits_the_bank() {
    let mut engine = Engine::new().unwrap();
    let source = "import looks from 'NODE'; export default { ...looks, inputs: { ...looks.inputs, record: input(any(), {}), select: input(number(), -1) } }";
    engine
        .register(
            "looks",
            source.replace("NODE", &crate::common::node_path("looks")),
        )
        .await
        .unwrap();
    let graph = crate::common::graph(json!({"bank":{"kind":"looks"}}));
    let mut bank = crate::hand::Hand::new(engine, graph);
    let red = json!({"light":[1,0,0,1],"position":[2,3],"on":true,"cue":"red","size":2});
    let blue = json!({"light":[0,0,1,1],"position":[3,5],"on":false,"cue":"blue","size":3});
    let press = json!({"gesture":"press"});
    bank.set(json!({"record":red}));
    let store = &bank.grips("press")[0].0;
    let saved = bank.act(store, press.clone());
    assert_eq!(saved["slots"][0]["values"], red);
    bank.live.step().unwrap();
    bank.set(json!({"record":blue}));
    assert_eq!(*bank.output("look"), blue);
    let recall = &bank.grips("press")[0].0;
    assert_eq!(bank.act(recall, press), json!({}));
    bank.live.step().unwrap();
    bank.set(json!({}));
    assert_eq!(*bank.output("look"), red);
    bank.set(json!({"record":{"size":null}}));
    assert!(bank.output("look").is_null());
    bank.set(json!({"record":blue}));
    assert_eq!(*bank.output("look"), red);
    bank.live.reset().unwrap();
    bank.set(json!({}));
    assert_eq!(*bank.output("look"), blue);
    bank.set(json!({"select":0}));
    assert_eq!(*bank.output("look"), red);
    assert_eq!(*bank.setting("slots"), saved["slots"]);
}

#[tokio::test]
async fn request_replaces_a_slow_reply_and_keeps_the_last_good_one() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let address = format!("http://{}/", server.local_addr().unwrap());
    let mut engine = Engine::new().unwrap();
    let folder = tempfile::tempdir_in("target").unwrap();
    let cache = json!(folder.path().real().unwrap());
    let source = format!(
        "process.env.GEMMA_LENT_CACHE = {cache}; {}",
        library_node("request")
    );
    engine.register("request", source).await.unwrap();
    let mut graph = crate::common::graph(json!({"ask":{"kind":"request","settings":{
        "address":address,"body":"hi","send":true
    }}}));
    let mut live = engine.live(&graph).unwrap();
    let mut time = std::time::Duration::ZERO;
    let mut tick = |live: &mut LiveGraph| {
        time += std::time::Duration::from_millis(20);
        live.play_to(time).unwrap();
        live.refresh(&["ask".into()]).unwrap();
    };
    let accept = || {
        let mut client = until(|| server.accept()).0;
        client.set_nonblocking(false).unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = vec![];
        while !request.ends_with(b"\r\n\r\nhi") {
            let mut byte = [0];
            client.read_exact(&mut byte).unwrap();
            request.extend(byte);
        }
        assert!(request.starts_with(b"POST / HTTP/1.1"));
        client
    };
    live.perform(true).unwrap();
    live.play_press("ask", 1).unwrap();
    live.step().unwrap();
    assert!(server.accept().is_err());
    tick(&mut live);
    assert_eq!(live.results()["ask"]["waiting"], false);
    live.play_press("ask", 1).unwrap();
    tick(&mut live);
    assert_eq!(live.results()["ask"]["waiting"], true);
    let mut slow = accept();
    live.play_press("ask", 1).unwrap();
    tick(&mut live);
    write!(accept(), "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nnew").unwrap();
    until(|| {
        tick(&mut live);
        live.results()["ask"]["text"] == "new"
    });
    let _ = write!(slow, "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nold");
    for send in [false, true] {
        graph.nodes[0].config.insert("send".into(), json!(send));
        live.update(&graph).unwrap();
        tick(&mut live);
    }
    write!(accept(), "HTTP/1.1 503 Busy\r\nContent-Length: 0\r\n\r\n").unwrap();
    until(|| {
        tick(&mut live);
        live.errors()
            .get("ask")
            .is_some_and(|error| error.contains("503"))
    });
    assert_eq!(live.results()["ask"]["text"], "new");
    assert_eq!(live.results()["ask"]["waiting"], false);
    live.play_press("ask", 1).unwrap();
    graph.nodes[0]
        .config
        .insert("address".into(), json!(format!("{address}other")));
    live.update(&graph).unwrap();
    tick(&mut live);
    assert_eq!(live.results()["ask"]["waiting"], false);
    assert!(live.results()["ask"]["text"].is_null());
    graph.nodes[0]
        .config
        .insert("address".into(), json!(address));
    live.update(&graph).unwrap();
    until(|| {
        tick(&mut live);
        live.results()["ask"]["text"] == "new"
    });
    assert!(server.accept().is_err());
    live.play_press("ask", 1).unwrap();
    tick(&mut live);
    accept().write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: 4\r\n\r\n\xff\xd8\xff\xd9").unwrap();
    until(|| {
        tick(&mut live);
        live.errors()
            .get("ask")
            .is_some_and(|error| error.contains("isn't text"))
    });
    assert_eq!(live.results()["ask"]["text"], "new");
    live.reset().unwrap();
    until(|| {
        tick(&mut live);
        live.results()["ask"]["text"] == "new"
    });
    assert!(server.accept().is_err());
}
