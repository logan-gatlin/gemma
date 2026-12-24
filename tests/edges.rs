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

const WAIT: &str =
    "export default { delay: 'ms', inputs: { v: any(), ms: input(number(), 1000) }, outputs: { v: any() },
        execute: ({ inputs }) => ({ v: inputs.v }) };";
const GIVE: &str =
    "export default { config: { v: null, ms: null }, outputs: { v: any(), ms: number() },
    execute: ({ config }) => config };";

#[test]
fn a_delay_ends_on_the_last_value_it_was_given() {
    let nodes = json!([{"id": "g", "kind": "give"}, {"id": "w", "kind": "wait"}]);
    let mut graph = graph(nodes, &[("g.v", "w.v"), ("g.ms", "w.ms")]);
    let mut live = engine(&[("give", GIVE), ("wait", WAIT)])
        .live(&graph)
        .unwrap();
    let ids = ["w".to_owned()];
    let mut shown = |at: u64, v: Value, wait: Value| {
        for (key, value) in [("v", v), ("ms", wait)] {
            graph.nodes[0].config.insert(key.into(), value);
        }
        live.update(&graph).unwrap();
        live.refresh_at(&ids, ms(at)).unwrap();
        (
            live.results()["w"]["v"].clone(),
            live.errors().get("w").cloned(),
        )
    };
    for (at, v, wait, out) in [
        (0, 1, json!(0), json!(1)),
        (100, 2, json!(1000), json!(1)),
        (200, 3, json!(100), json!(1)),
        (400, 3, json!(100), json!(3)),
        (1500, 3, json!(100), json!(3)),
        (1600, 4, json!(1000), json!(3)),
        (1700, 4, json!(0), json!(4)),
        (1800, 5, json!(1000), json!(4)),
        (1900, 5, json!(null), json!(null)),
        (3000, 5, json!(null), json!(null)),
        (3100, 5, json!(100), json!(null)),
        (3300, 5, json!(100), json!(5)),
    ] {
        assert_eq!(shown(at, json!(v), wait), (out, None), "{at}");
    }
    let error = shown(3400, json!(5), json!(-2)).1.unwrap();
    assert!(error.contains("ms: Expected a duration of 0 ms or more, got -2"));
}

#[test]
fn values_that_cannot_be_kept_are_named() {
    for (value, message) in [
        ("{ x: 0 / 0 }", "x: expected a finite number, got NaN"),
        ("[1 / 0]", "v[0]: expected a finite number, got Infinity"),
        ("{ a: undefined }", "a: has no value"),
        ("new Map()", "v: expected plain data, got Map"),
        (
            "new Float32Array(1)",
            "v: expected plain data, got Float32Array",
        ),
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
