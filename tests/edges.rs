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
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), ms(2000)).unwrap();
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
        validate: { on(on) { if (!on) JSON.parse("😀"); } },
        execute: () => ({ half: "😀"[0], text: "C:\\ud83d" }),
        display: ({ outputs }) => [ui.field(gp.text(outputs.half)), ui.field(gp.text(outputs.text))],
    };"#;
    let nodes = json!([{"id": "t", "kind": "text"}, {"id": "p", "kind": "parse"}, {"id": "h", "kind": "half"}]);
    let mut graph = graph(nodes, &[("t.text", "p.text")]);
    let mut live = engine(&[("text", text), ("parse", parse), ("half", half)])
        .live(&graph)
        .unwrap();
    let ids = ["t", "p", "h"].map(String::from);
    let mut presenter = Presenter::default();
    live.advance_to(ms(5), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false, None)(&mut presenter).unwrap();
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

#[test]
fn values_that_cannot_be_kept_are_named() {
    for (value, message) in [
        ("{ x: 0 / 0 }", "x: expected a finite number, got NaN"),
        ("[1 / 0]", "v[0]: expected a finite number, got Infinity"),
        (
            "new Float32Array([1, NaN])",
            "v[1]: expected a finite number, got NaN",
        ),
        ("{ a: undefined }", "a: has no value"),
        ("new Map()", "v: expected plain data, got Map"),
    ] {
        let source = format!(
            "export default {{ outputs: {{ v: any() }}, execute: () => ({{ v: {value} }}) }};"
        );
        let mut engine = engine(&[("bad", &source)]);
        let mut plan = engine
            .compile(&graph(json!([{"id": "b", "kind": "bad"}]), &[]))
            .unwrap();
        let error = plan.run().unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn zero_has_no_sign() {
    let zero = "export default { outputs: { v: any(), n: number() }, execute: () => ({ v: [-0], n: -0 }) };";
    let look = "export default { inputs: { n: number() }, outputs: { s: string() },
        execute: ({ inputs: { n } }) => ({ s: String(1 / n) }) };";
    let nodes = json!([{"id": "z", "kind": "zero"}, {"id": "l", "kind": "look"}]);
    let mut engine = engine(&[("zero", zero), ("look", look)]);
    let mut plan = engine.compile(&graph(nodes, &[("z.n", "l.n")])).unwrap();
    assert_eq!(plan.run().unwrap()["l"]["s"], "Infinity");
}

#[test]
fn a_picture_drawn_later_shows_its_own_moment_and_moves() {
    let film = "export default { outputs: { image: texture() }, execute: () => ({
        image: createTexture({ width: 1, height: 1 }, () => new Uint8Array(4).fill(performance.now())) }) };";
    let look = "export default { inputs: { image: texture() }, outputs: { n: number() },
        execute: ({ inputs }) => ({ n: readBuffer(inputs.image)[0] }) };";
    let nodes = json!([{"id": "f", "kind": "film"}, {"id": "l", "kind": "look"}]);
    let graph = graph(nodes, &[("f.image", "l.image")]);
    let kinds = [("film", film), ("look", look)];
    let mut live = engine(&kinds).live(&graph).unwrap();
    let mut engine = engine(&kinds);
    let mut plan = engine.compile(&graph).unwrap();
    for at in [0, 50, 100, 200] {
        assert_eq!(plan.run_at(ms(at)).unwrap()["l"]["n"], at);
        assert!(live.refresh_at(&["l".into()], ms(at)).unwrap());
        assert_eq!(live.results()["l"]["n"], at);
    }
}
