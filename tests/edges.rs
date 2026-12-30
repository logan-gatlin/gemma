use crate::common::graph;
use crate::fixture::Fixture;
use gemma::{Engine, Presenter};
use serde_json::json;
use std::time::Duration;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn engine(nodes: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), ms(2000)).unwrap();
    for (kind, source) in nodes {
        engine.fixture(kind, source).unwrap();
    }
    engine
}

#[test]
fn half_an_emoji_harms_neither_the_frame_nor_the_engine() {
    let text = "export default class { text = '😀'; static test = 'fields text:string; in text; out text:string'; execute(given) { return given; } };";
    let parse = r#"export default class {
        static test = 'in text:string; out value:unknown';
        execute(rows) { return rows.map(({ text }) => ({ value: JSON.parse(text) })); }
    };"#;
    let half = r#"export default class {
        on = true;
        static test = 'fields on:boolean; in on; out half:string text:string';
        execute(rows) { return rows.map(({ on }) => on ? ({ half: "😀"[0], text: "C:\\ud83d" }) : JSON.parse("😀")); }
        display() { const {half,text} = all().outputs[0] ?? {}; return gp.text(half).child(gp.text(text)); }
    };"#;
    let nodes = json!({
        "t":{"kind":"text"},
        "p":{"kind":"parse","inputs":{"text":"t.text"}},
        "h":{"kind":"half"}
    });
    let mut graph = graph(nodes);
    let mut live = engine(&[("text", text), ("parse", parse), ("half", half)])
        .live(&graph)
        .unwrap();
    let ids = ["t", "p", "h"].map(String::from);
    let mut presenter = Presenter::default();
    live.advance_to(ms(5), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert!(frame.errors["p"].contains("Unrecognized token '\u{fffd}'"));
    let shown = frame.displays["h"]["card"].to_string();
    assert!(
        shown.contains('\u{fffd}') && shown.contains(r"C:\\ud83d"),
        "{shown}"
    );
    graph.nodes[2].config.insert("on".into(), json!(false));
    live.update(&graph).unwrap();
    live.advance_to(ms(6), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    let error = &frame.errors["h"];
    assert!(error.contains('\u{fffd}'), "{error}");
    let progress = live.advance_to(ms(6), 100).unwrap();
    assert_eq!(progress.tick, live.advance_to(ms(6), 100).unwrap().tick);
    assert!(live.refresh_at(&ids, ms(7)).is_ok());
    assert_eq!(live.results()["t"]["text"][0], "😀");
}

#[test]
fn values_that_cannot_be_kept_are_named() {
    for (value, message) in [
        ("{ x: 0 / 0 }", "x: expected a finite number, got NaN"),
        ("[1 / 0]", "v[0][0]: expected a finite number, got Infinity"),
        ("[undefined]", "v[0][0]: has no value"),
        ("new Map()", "v[0]: expected plain data, got Map"),
    ] {
        let source = format!(
            "export default class {{ static test = 'out v:unknown'; execute() {{ return [{{ v: {value} }}]; }} }};"
        );
        let mut engine = engine(&[("bad", &source)]);
        let mut plan = engine.compile(&graph(json!({"b":{"kind":"bad"}}))).unwrap();
        let error = plan.run().unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn zero_has_no_sign() {
    let zero = "export default class { static test = 'out v:unknown n:number'; execute() { return [{ v: [-0], n: -0 }]; } };";
    let look = "export default class {
        static test = 'in n:number; out s:string';
        execute(rows) { return rows.map(({ n }) => ({ s: String(1 / n) })); }
    };";
    let nodes = json!({"z":{"kind":"zero"},"l":{"kind":"look","inputs":{"n":"z.n"}}});
    let mut engine = engine(&[("zero", zero), ("look", look)]);
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    assert_eq!(plan.run().unwrap()["l"]["s"][0], "Infinity");
}

#[test]
fn a_picture_drawn_later_shows_its_own_moment_and_moves() {
    let film = "export default class {
        static test = 'out image:texture';
        execute() {
        const now = performance.now();
        return [{ image: { width: 1, height: 1, data: () => new Uint8Array(4).fill(now) } }]; }
    };";
    let look = "export default class {
        static test = 'in image:texture; out n:number';
        execute(rows) { return rows.map(({ image }) => ({ n: image ? image.data[0] : -1 })); }
    };";
    let nodes = json!({"f":{"kind":"film"},"l":{"kind":"look","inputs":{"image":"f.image"}}});
    let kinds = [("film", film), ("look", look)];
    for late in [false, true] {
        let mut graph = graph(nodes.clone());
        graph.ticks = 1000;
        graph.connections[0].late = late;
        let mut live = engine(&kinds).live(&graph).unwrap();
        let mut engine = engine(&kinds);
        let mut plan = engine.compile(&graph).unwrap();
        for at in [0, 1, 2, 3, 50, 100, 200] {
            let expected = at as i64 - i64::from(late);
            assert_eq!(plan.run_at(ms(at)).unwrap()["l"]["n"][0], expected);
            assert!(live.refresh_at(&["l".into()], ms(at)).unwrap());
            assert_eq!(live.results()["l"]["n"][0], expected);
        }
    }
}
