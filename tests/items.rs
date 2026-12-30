use crate::common::every_ms;
use crate::fixture::Fixture;
use gemma::{Connection, Endpoint, Engine, LiveGraph, Presenter, Shape};
use serde_json::{Value, json};
use std::time::Duration;

fn engine() -> Engine {
    let mut engine = Engine::new().unwrap();
    let mut add = |kind: &str, body: &str| {
        engine
            .fixture(kind, format!("export default class {{ {body} }}"))
            .unwrap();
    };
    for (kind, shape) in [
        ("numbers", "number"),
        ("flags", "boolean"),
        ("points", "vector3"),
        ("tint", "color"),
        ("rows", "unknown"),
        ("lists", "number[]"),
    ] {
        add(
            kind,
            &format!(
                "
            static test = 'fields ticks:unknown[]; out out:{shape}[]';
            ticks = [];
            execute() {{
                const ticks = this.ticks;
                const tick = Math.min(performance.now(), ticks.length - 1);
                return [{{ out: ticks[tick] }}];
            }}
        "
            ),
        );
    }
    add("add", "
        b = 100;
        static test = 'fields b:number; in a:number b; out y:number';
        execute(rows) { return rows.map(({ a, b }) => ({ y: a === null || b === null ? null : a + b })); }
    ");
    add(
        "terms",
        "
        static test = 'in term*?:number; out y:number[]';
        execute(rows) { return rows.map(({ term }) => ({ y: term })); }
    ",
    );
    add("double", "
        static test = 'in x:number; out y:number';
        execute(rows) { return rows.map(({ x }) => ({ y: x === null ? null : x * 2 })); }
        display({ x }) {
            const { inputs, outputs, index } = all();
            return gp.text(JSON.stringify([index, x, inputs.map(row => row.x), outputs.map(row => row.y)]));
        }
    ");
    add(
        "say",
        "
        static test = 'in x:string; out y:string';
        execute(rows) { return rows.map(({ x }) => ({ y: x })); }
    ",
    );
    add(
        "place",
        "static test = 'in at:vector2; out at:vector2'; execute(rows) { return rows; }",
    );
    add(
        "length",
        "
        static test = 'in list:number[]; out count:number';
        execute(rows) { return rows.map(({ list }) => ({ count: list?.length ?? null })); }
    ",
    );
    add(
        "strict",
        "
        static test = 'in x:number; out y:number';
        execute(rows) {
            return rows.map(({ x }) => {
                if (x < 0) throw Error('below zero: ' + x);
                return { y: x };
            });
        }
    ",
    );
    engine
}

struct Lab {
    live: LiveGraph,
    next: u64,
}

impl Lab {
    fn new(nodes: Value) -> Self {
        let live = engine().live(&every_ms(nodes)).unwrap();
        Self { live, next: 0 }
    }

    fn step(&mut self) -> &mut Self {
        let time = Duration::from_millis(self.next);
        let ids: Vec<String> = self.live.interfaces().keys().cloned().collect();
        self.live.refresh_at(&ids, time).unwrap();
        self.next += 1;
        self
    }

    fn see(&self, node: &str, port: &str) -> &Value {
        &self.live.results()[node][port]
    }
}

#[test]
fn lists_pair_by_position_and_a_single_value_repeats() {
    let mut lab = Lab::new(json!({
        "a": {"kind":"numbers", "values":{"ticks":[[1, 2], [1, 2, 3], [1]]}},
        "b": {"kind":"numbers", "values":{"ticks":[[5, 6]]}},
        "add": {"kind":"add", "inputs":{"a":"a.out", "b":"b.out"}},
        "local": {"kind":"add", "inputs":{"a":"a.out"}}
    }));
    assert_eq!(lab.step().see("add", "y"), &json!([6, 8]));
    assert_eq!(lab.see("local", "y"), &json!([101, 102]));
    lab.step();
    let error = &lab.live.errors()["add"];
    assert!(error.contains("A has 3 items, but B has 2"), "{error}");
    assert_eq!(lab.step().see("add", "y"), &json!([6, 7]));
    assert!(lab.live.errors().is_empty());
}

#[test]
fn a_list_can_hold_empty_arrays_and_gaps_or_have_no_rows() {
    let mut lab = Lab::new(json!({
        "items": {"kind":"lists", "values":{"ticks":[[[1, 2], [], null], [], [null]]}},
        "each": {"kind":"length", "inputs":{"list":"items.out"}}
    }));
    for expected in [json!([2, 0, null]), json!([]), json!([null])] {
        assert_eq!(lab.step().see("each", "count"), &expected);
    }
}

#[test]
fn growing_inputs_keep_their_order_in_every_row() {
    let mut lab = Lab::new(json!({
        "one": {"kind":"numbers", "values":{"ticks":[[1, 5]]}},
        "two": {"kind":"numbers", "values":{"ticks":[[2]]}},
        "items": {"kind":"terms", "inputs":{"term0":"one.out", "term2":"two.out"}}
    }));
    assert_eq!(lab.step().see("items", "y"), &json!([[1, 2], [5, 2]]));
}

#[test]
fn an_exception_stops_the_whole_list_and_new_inputs_can_run_again() {
    let mut lab = Lab::new(json!({
        "source": {"kind":"numbers", "values":{"ticks":[[1, -2, 3], [1, 2, 3]]}},
        "strict": {"kind":"strict", "inputs":{"x":"source.out"}}
    }));
    lab.step();
    assert!(lab.live.errors()["strict"].contains("below zero: -2"));
    assert!(lab.see("strict", "y").is_null());
    assert_eq!(lab.step().see("strict", "y"), &json!([1, 2, 3]));
    assert!(lab.live.errors().is_empty());
}

#[test]
fn a_port_for_two_numbers_leaves_the_third_of_a_place_out() {
    let many: Vec<_> = (0..100).map(|i| json!([i, i + 1, 9])).collect();
    let flat: Vec<_> = (0..100).map(|i| json!([i, i + 1])).collect();
    let mut lab = Lab::new(json!({
        "three": {"kind":"points", "values":{"ticks":[[[1, 2, 3]]]}},
        "many": {"kind":"points", "values":{"ticks":[many]}},
        "color": {"kind":"tint", "values":{"ticks":[[[1, 0, 0, 1]]]}},
        "one": {"kind":"place", "inputs":{"at":"three.out"}},
        "long": {"kind":"place", "inputs":{"at":"many.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("one", "at"), &json!([[1, 2]]));
    assert_eq!(lab.see("long", "at"), &json!(flat));
    let two: Shape =
        serde_json::from_value(json!({"type": "vector", "items": {"type": "number"}, "length": 2}))
            .unwrap();
    assert!(two.takes(&lab.live.interfaces()["three"].outputs["out"]));
    assert!(!two.accepts(&lab.live.interfaces()["color"].outputs["out"]));
}

#[test]
fn a_yes_or_no_counts_as_a_number_and_a_number_is_written_as_text() {
    let mut lab = Lab::new(json!({
        "on": {"kind":"flags", "values":{"ticks":[[true, false]]}},
        "size": {"kind":"numbers", "values":{"ticks":[[37.7749295], [null]]}},
        "sizes": {"kind":"numbers", "values":{"ticks":[[1, 0.25]]}},
        "yes": {"kind":"flags", "values":{"ticks":[[true]]}},
        "half": {"kind":"rows", "values":{"ticks":[[0.1 + 0.2]]}},
        "count": {"kind":"double", "inputs":{"x":"on.out"}},
        "bit": {"kind":"double", "inputs":{"x":"yes.out"}},
        "word": {"kind":"say", "inputs":{"x":"size.out"}},
        "words": {"kind":"say", "inputs":{"x":"sizes.out"}},
        "loose": {"kind":"say", "inputs":{"x":"half.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("word", "y"), &json!(["37.7749295"]));
    for (from, to, tip) in [
        (["size", "out"], ["word", "x"], "37.7749 → “37.7749295”"),
        (["yes", "out"], ["bit", "x"], "true → 1"),
        (["sizes", "out"], ["words", "x"], "1, 0.25 → “1”, “0.25”"),
    ] {
        let [from, to] = [from, to].map(|end| end.map(str::to_owned));
        let [from, to] = [from, to].map(|[node, port]| Endpoint { node, port });
        let wire = Connection::new(from, to);
        let paint = lab.live.prepare_preview(&[], Some(&wire), false);
        let frame = paint(&mut Presenter::default()).unwrap();
        assert_eq!(frame.sample.as_deref(), Some(tip));
    }
    assert_eq!(lab.see("count", "y"), &json!([2, 0]));
    assert_eq!(lab.see("bit", "y"), &json!([2]));
    assert_eq!(lab.see("words", "y"), &json!(["1", "0.25"]));
    assert_eq!(lab.see("loose", "y"), &json!(["0.30000000000000004"]));
    assert_eq!(lab.step().see("word", "y"), &json!([null]));
    let shape = |kind| serde_json::from_value::<Shape>(kind).unwrap();
    let [flag, number, text] =
        ["boolean", "number", "string"].map(|kind| shape(json!({"type": kind})));
    let either = shape(json!({"type": "union", "union": [{"type": "string"}, {"type": "number"}]}));
    assert!(number.rewrites(&flag) && text.rewrites(&number) && !either.rewrites(&number));
    assert!(!text.takes(&flag) && !number.takes(&text) && !flag.takes(&number));
}

#[test]
fn a_card_shows_one_item_and_can_read_them_all() {
    let mut lab = Lab::new(json!({
        "source": {"kind":"numbers", "values":{"ticks":[[1, 2, 3]]}},
        "face": {"kind":"double", "inputs":{"x":"source.out"}}
    }));
    lab.step();
    let mut presenter = Presenter::default();
    for (pick, index) in [(0, 0), (1, 1), (9, 2)] {
        lab.live.pick(vec![pick]);
        let show = lab.live.prepare_preview(&["face".into()], None, false);
        let card = &show(&mut presenter).unwrap().displays["face"];
        assert_eq!(card["item"], json!([[index, 3]]));
        let expected = json!([index, index + 1, [1, 2, 3], [2, 4, 6]]);
        assert_eq!(card["card"]["root"]["text"], expected.to_string());
    }
}
