use gemma::{Engine, Graph, Presenter};
use serde_json::{Value, json};
use std::time::Duration;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    let end = |end: &str| {
        let (node, port) = end.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let wires: Vec<_> = wires
        .iter()
        .map(|(from, to)| json!({"from": end(from), "to": end(to)}))
        .collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": wires})).unwrap()
}

fn engine(nodes: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::for_editor(include_str!("../src/prelude.js"), ms(2000)).unwrap();
    for (kind, source) in nodes {
        engine.register_at(kind, source, None).unwrap();
    }
    engine
}

#[test]
fn half_an_emoji_harms_neither_the_frame_nor_the_engine() {
    let text = "export default { config: { text: '😀' }, outputs: { text: string() }, execute: ({ config }) => config };";
    let parse = r#"export default { inputs: { text: string() }, outputs: { value: any() },
        execute: ({ inputs }) => ({ value: JSON.parse(inputs.text) }) };"#;
    let half = r#"export default {
        config: { on: true }, outputs: { half: string(), text: string() },
        validate: { on: on => { if (!on) JSON.parse("😀"); return true; } },
        execute: () => ({ half: "😀"[0], text: "C:\\ud83d" }),
        display: ({ output }) => [ui.labelValue("half", output("half")), ui.labelValue(output("text"), "")],
    };"#;
    let nodes = json!([{"id": "t", "kind": "text"}, {"id": "p", "kind": "parse"}, {"id": "h", "kind": "half"}]);
    let mut graph = graph(nodes, &[("t.text", "p.text")]);
    let mut live = engine(&[("text", text), ("parse", parse), ("half", half)])
        .live(&graph)
        .unwrap();
    let ids = ["t", "p", "h"].map(String::from);
    let mut presenter = Presenter::default();
    live.advance_to(ms(5), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert!(frame.errors["p"].contains("Unrecognized token '\u{fffd}'"));
    let shown = frame.displays["h"]["widgets"].to_string();
    assert!(
        shown.contains('\u{fffd}') && shown.contains(r"C:\\ud83d"),
        "{shown}"
    );
    graph.nodes[2].config.insert("on".into(), json!(false));
    let error = live.update(&graph).unwrap_err().to_string();
    assert!(error.contains('\u{fffd}'), "{error}");
    let progress = live.advance_to(ms(6), 100).unwrap();
    assert_eq!(progress.tick, live.advance_to(ms(6), 100).unwrap().tick);
    assert!(live.refresh_at(&ids, ms(7)).is_ok());
    assert_eq!(live.results()["t"]["text"], "😀");
}
