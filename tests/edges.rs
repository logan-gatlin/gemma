use crate::common::{cable, wired};
use gemma::{Engine, Graph, Presenter};
use serde_json::{Value, json};
use std::time::Duration;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    wired(nodes, wires.iter().map(|(from, to)| cable(from, to)))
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
    let text = "export default { settings: { text: setting(string(), '😀') }, outputs: { text: string() }, execute: (given) => given };";
    let parse = r#"export default { inputs: { text: string() }, outputs: { value: any() },
        execute: ({ text }) => ({ value: JSON.parse(text) }) };"#;
    let half = r#"export default {
        settings: { on: setting(boolean(), true, "", { check(on) { if (!on) JSON.parse("😀"); } }) }, outputs: { half: string(), text: string() },
        execute: () => ({ half: "😀"[0], text: "C:\\ud83d" }),
        display: ({ outputs }) => [ui.field(gp.text(outputs.half)), ui.field(gp.text(outputs.text))],
    };"#;
    let nodes = json!({"t":{"kind":"text"},"p":{"kind":"parse"},"h":{"kind":"half"}});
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
    live.update(&graph).unwrap();
    let error = &live.interfaces()["h"].refused["on"].message;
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
            .compile(&graph(json!({"b":{"kind":"bad"}}), &[]))
            .unwrap();
        let error = plan.run().unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn zero_has_no_sign() {
    let zero = "export default { outputs: { v: any(), n: number() }, execute: () => ({ v: [-0], n: -0 }) };";
    let look = "export default { inputs: { n: number() }, outputs: { s: string() },
        execute: ({ n }) => ({ s: String(1 / n) }) };";
    let nodes = json!({"z":{"kind":"zero"},"l":{"kind":"look"}});
    let mut engine = engine(&[("zero", zero), ("look", look)]);
    let mut plan = engine.compile(&graph(nodes, &[("z.n", "l.n")])).unwrap();
    assert_eq!(plan.run().unwrap()["l"]["s"], "Infinity");
}

#[test]
fn a_picture_drawn_later_shows_its_own_moment_and_moves() {
    let film = "export default { outputs: { image: texture() }, execute: () => ({
        image: createTexture({ width: 1, height: 1 }, () => new Uint8Array(4).fill(performance.now())) }) };";
    let look = "export default { inputs: { image: texture() }, outputs: { n: number() },
        execute: ({ image }) => ({ n: image ? readBuffer(image)[0] : -1 }) };";
    let nodes = json!({"f":{"kind":"film"},"l":{"kind":"look"}});
    let kinds = [("film", film), ("look", look)];
    for late in [false, true] {
        let mut graph = graph(nodes.clone(), &[("f.image", "l.image")]);
        graph.ticks = 1000;
        graph.connections[0].late = late;
        let mut live = engine(&kinds).live(&graph).unwrap();
        let mut engine = engine(&kinds);
        let mut plan = engine.compile(&graph).unwrap();
        for at in [0, 1, 2, 3, 50, 100, 200] {
            let expected = at as i64 - i64::from(late);
            assert_eq!(plan.run_at(ms(at)).unwrap()["l"]["n"], expected);
            assert!(live.refresh_at(&["l".into()], ms(at)).unwrap());
            assert_eq!(live.results()["l"]["n"], expected);
        }
    }
}

#[test]
fn a_nested_item_reads_the_whole_list_and_remembers_its_own_feedback() {
    let rows = "export default { outputs: { x: array(array(struct({ id: number() }))) },
        execute() {
            const tick = performance.now(), first = [{id:1}, {id:2}];
            const x = [tick === 1 ? first.reverse() : first, [{id:3}]];
            if (tick === 3) x.push([]);
            return { x };
        } }";
    let item = "export default { inputs: { x: struct({id:number()}), p: number() },
        outputs: { y: number(), z: number(), count: number() },
        execute({ x, p }, last) {
            const [given, held] = all(), y = x.id * 10;
            if (given.p[held.item] !== p) throw 'feedback out of order';
            if (x.id === 3) return { y, z: given.x[0].id, count: (last.count ?? 0) + 1 };
            const i = held.x?.findIndex(row => row.id === x.id);
            if (held.p?.[i] !== last.p) throw 'previous feedback out of order';
            return { y, z: last.p ?? -1 };
        } }";
    let nodes = json!({"s":{"kind":"rows"},"n":{"kind":"item","inputs":{"x":"s.x","p":"~n.y"}}});
    let graph = serde_json::from_value(json!({"ticks":1000,"nodes":nodes})).unwrap();
    let mut engine = engine(&[("rows", rows), ("item", item)]);
    let mut run = engine.compile(&graph).unwrap();
    for (tick, seen) in [(1, json!([[-1, -1], [2]])), (2, json!([[10, 20], [1]]))] {
        assert_eq!(run.run_at(ms(tick)).unwrap()["n"]["z"], seen);
    }
    for tick in [3, 4] {
        assert_eq!(run.run_at(ms(tick)).unwrap()["n"]["count"][1][0], 3);
    }
}
