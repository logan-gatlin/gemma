use crate::common::every_ms;
use crate::patience::until;
use gemma::{Connection, Endpoint, Engine, LiveGraph, Presenter, Shape};
use serde_json::{Value, json};
use std::{fs, time::Duration};

const NODES: &[(&str, &str)] = &[
    ("double", "inputs: { x: number() }, outputs: { y: number() }, execute: ({ x }) => x === null ? null : { y: x * 2 }"),
    ("add", "inputs: { a: number(), b: input(number(), 100) }, outputs: { y: number() },
        execute: ({ a, b }) => a === null || b === null ? null : { y: a + b }"),
    ("plus", "inputs: { a: number(), b: number() }, outputs: { y: number() },
        execute: ({ a, b }) => ({ y: (a ?? 0) + (b ?? 0) })"),
    ("sum", "inputs: { list: array(number()) }, outputs: { y: number() },
        execute: ({ list }) => list === null ? null : { y: list.reduce((a, b) => a + b, 0) }"),
    ("length", "inputs: { list: union(any(), array(any())) }, outputs: { y: number() },
        execute: ({ list }) => ({ y: list?.length ?? -1 })"),
    ("norm", "inputs: { v: vector(3) }, outputs: { y: number() },
        execute: ({ v }) => v === null ? null : { y: Math.hypot(...v) }"),
    ("either", "inputs: { v: union(number(), vector(3)) }, outputs: { y: string() },
        execute: ({ v }) => ({ y: v === null ? 'none' : typeof v === 'number' ? 'number' : 'vector' })"),
    ("place", "inputs: { at: input(vector(2), [1, 2]) }, outputs: { at: vector(2) },
        execute: ({ at }) => ({ at })"),
    ("total", "inputs: { x: number() }, outputs: { y: number() },
        execute: ({ x }, { y = 0 }) => (performance.now(), { y: y + (x ?? 0) })"),
    ("tally", "inputs: { item: struct({ id: any(), x: number() }) }, outputs: { y: number() },
        execute({ item }, { seen = 0 }) {
            if (!(item?.x < 1)) performance.now();
            return { y: seen + (item?.x ?? 0), seen: seen + (item?.x ?? 0) };
        }"),
    ("idle", "inputs: { x: number() }, outputs: { y: number() },
        execute({ x }) { appendFileSync('log', x + ' '); if (x === 5) performance.now(); return { y: x }; }"),
    ("runs", "inputs: { x: number() }, outputs: { y: number() },
        execute: ({ x }, { y = 0 }) => ({ y: y + 1 })"),
    ("terms", "inputs: { term: () => input(optional(number()), null) }, outputs: { y: string() },
        execute: ({ term }, last) => ({ y: JSON.stringify([Object.values(term), last.term && Object.values(last.term), last.term !== undefined && term !== last.term, Object.keys(term)]) })"),
    ("age", "inputs: { x: number() }, outputs: { y: number() },
        execute: ({ x }) => ({ y: x + 100 * performance.now() })"),
    ("strict", "inputs: { x: number() }, outputs: { y: number() },
        execute({ x }) { if (x < 0) throw Error('below zero: ' + x); return x === null ? null : { y: x }; }"),
    ("log", "inputs: { x: number(), by: input(number(), 1) }, outputs: { y: number() },
        execute({ x, by }) { appendFileSync('log', x + ' '); return { y: x * by }; }"),
    ("tag", "inputs: { x: number() }, outputs: { name: string(), spot: struct({ at: vector(2), odd: boolean() }) },
        execute: ({ x }) => ({ name: x === 1 ? null : 'n' + x, spot: x === 0 ? null : { at: [x, 0], odd: x === 1 } })"),
    ("later", "inputs: { x: number() }, outputs: { y: number() },
        execute({ x }, { state: [next, y] = [null, null] }) { performance.now(); return { y, state: [x, next] }; }"),
    ("say", "inputs: { x: string() }, outputs: { y: string() }, execute: ({ x }) => ({ y: x })"),
    ("first", "inputs: { x: string() }, outputs: { y: string() }, execute: ({ x }) => ({ y: x?.[0] ?? null })"),
    ("keep", "inputs: { x: union(any(), array(any())) }, outputs: { y: string() },
        execute({ x }, old) { performance.now();
            const past = [...(old.state ?? []), x], seen = globalThis.seen ??= [];
            past.slice(0, -1).forEach((item, i) => { if (seen[i] !== undefined && item !== seen[i]) throw Error('copied ' + i); seen[i] = item; });
            const last = past.at(-1), mine = old.state?.at(-1);
            if (mine && !(Object.isFrozen(mine) && mine.every(row => typeof row !== 'object' || Object.isFrozen(row)))) throw Error('open');
            return { y: JSON.stringify(past.map(list => list.length)) + last.length, state: past };
        }"),
    ("set", "settings: { to: setting(array(any()), []) }, outputs: { out: array(number()) }, execute: ({ to }) => ({ out: to })"),
    ("slow", "inputs: { x: number() }, outputs: { y: number() }, async execute({ x }) {
            await Bun.sleep(1);
            appendFileSync('log', x + ' ');
            if (x < 0) throw Error('below zero');
            return { y: x * 2 };
        }"),
    ("send", "inputs: { x: number() }, outputs: {},
        execute({ x }) { write('log?append', x + ' '); }"),
    ("gate", r#"inputs: { x: any(), open: input(boolean(), true) }, outputs: () => ({ y: typeOf("x") }),
        execute: ({ x, open }) => ({ y: open ? x : null })"#),
    ("gaps", "inputs: { list: array(number()) }, outputs: { list: array(number()) },
        execute: ({ list }) => ({ list: list?.map(x => x ?? 0).toSpliced(1, 0, null) ?? null })"),
    ("face", "inputs: { x: number() }, outputs: { y: number() }, execute: ({ x }) => ({ y: x * 2 }),
        display({x}, {y}) { const [given, current] = all();
            return gp.text(x + ' to ' + y + ', ' + (current.item + 1) + ' of ' + [given.x].flat().map((x, i) => x + '-' + [current.y].flat()[i]).join(' ')); }"),
    ("flip", "inputs: { v: vector(3) }, outputs: { v: vector(3) },
        execute: ({ v }) => v === null ? null : { v: v.toReversed() }"),
    ("before", r#"inputs: { x: union(any(), array(any())) }, outputs: () => ({ y: typeOf("x") }),
        execute: (_, last) => (performance.now(), { y: last.x ?? null })"#),
    ("recall", "inputs: { x: number() }, outputs: { y: string() },
        execute({ x }, { x: before = null, y = '', runs: ran = 0, words = null }) {
            const runs = ran + 1;
            if (runs <= 3 && performance.now() === 2 && x < 0) throw Error('below zero');
            return { y: JSON.stringify([runs, words, before, y?.length ?? 0, before !== null && x !== before]), runs, words: x === 0 ? null : 'at ' + x };
        }"),
    ("same", "inputs: { a: any(), b: any() }, outputs: { y: boolean() }, execute: ({ a, b }) => ({ y: equalValues(a, b) })"),
    ("loose", "inputs: { x: union(any(), array(any())) }, outputs: { y: any() }, execute: ({ x }) => ({ y: x })"),
    ("spoil", "inputs: { list: union(any(), array(any())) }, outputs: { y: number() }, execute({ list }) { list[0] = 9; return { y: 1 }; }"),
    ("break", "inputs: { list: union(any(), array(any())) }, outputs: { y: number() }, execute({ list }) { list[2].more.tags[1] = 'x'; return { y: 1 }; }"),
    ("cells", "inputs: { rows: union(any(), array(any())) }, outputs: { name: array(string()), n: array(number()) },
        execute: ({ rows }) => Object.fromEntries(['name', 'n'].map(key => [key, column('rows', key) ?? rows.map(row => row[key])]))"),
    ("many", r#"inputs: { list: array(any()) }, outputs: () => ({ list: typeOf("list") }), execute: ({ list }) => ({ list })"#),
    ("nest", "inputs: { list: array(array(number())) }, outputs: { list: array(array(number())) }, execute: ({ list }) => ({ list })"),
    ("spots", "inputs: { list: array(vector(2)) }, outputs: { list: array(vector(2)) }, execute: ({ list }) => ({ list })"),
    ("trim", "inputs: { list: array(struct({ id: number(), at: union(vector(2), literal(null)) })) }, outputs: { list: any() }, execute: ({ list }) => ({ list })"),
    ("away", "inputs: { list: array(any()) }, outputs: { list: array(any()) }, async execute({ list }) { return { list: [...list] }; }"),
    ("pass", r#"inputs: { x: union(any(), array(any())) }, outputs: () => ({ y: typeOf("x") }), execute: ({ x }) => ({ y: x })"#),
    ("kind", "inputs: { x: number() }, outputs: { y: struct({ kind: union(literal('dot'), literal('line')), x: number() }) },
        execute: ({ x }) => ({ y: x === 0 ? null : { kind: x < 0 ? 'box' : 'dot', x } })"),
    ("peek", "inputs: { x: struct({ id: number(), at: union(vector(2), literal(null)) }) }, outputs: { y: string() },
        execute: ({ x }) => ({ y: JSON.stringify(x) })"),
    ("fussy", "inputs: { x: struct({ at: vector(2), id: number() }) }, outputs: { y: any() },
        execute: ({ x }, last) => (performance.now(), ({ y: [x, last.x ?? null] }))"),
    ("wrap", "inputs: { x: number() },
        outputs: { y: struct({ at: union(vector(2), literal(null)), more: optional(struct({ tags: array(string()) })) }), any: any() },
        execute({ x }, last) { performance.now();
            const tags = [...last.y?.more?.tags ?? [], 't' + x];
            return { y: x === 0 ? { at: null } : { at: x < 0 ? [x] : [x, 1], more: { tags } }, any: x === 1 ? null : [{ x }, tags.length] };
        }"),
];

const TYPES: &[(&str, &str)] = &[
    ("number", "number()"),
    ("numbers", "array(number())"),
    ("three", "vector(3)"),
    ("trio", "array(number(), 3)"),
    ("points", "array(vector(3))"),
    ("grid", "array(array(number()))"),
    ("records", "array(struct({ id: string(), x: number() }))"),
    ("words", "array(string())"),
    ("flags", "array(boolean())"),
    ("rows", "any()"),
    (
        "deep",
        "array(struct({ id: number(), at: union(vector(2), literal(null)), more: optional(struct({ name: string(), tags: array(string()) })) }))",
    ),
    ("word", "string()"),
    ("tint", "color()"),
    ("mixed", "union(number(), array(number()))"),
];

struct Lab {
    folder: tempfile::TempDir,
    live: LiveGraph,
    next: u64,
}

fn engine(folder: &tempfile::TempDir) -> Engine {
    let budget = Some(Duration::from_secs(1));
    let prelude = include_str!("../src/prelude.ts");
    let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
    let mut add = |kind: &str, body: &str| {
        let source = format!(
            "import {{ appendFileSync }} from 'node:fs'; import {{ column, equalValues, literal }} from '@gemma/core/internal.ts'; import {{ write }} from '@gemma/core'; export default {{ {body} }}"
        );
        engine.register_at(kind, &source, None).unwrap();
    };
    for (kind, body) in NODES {
        add(kind, body);
    }
    for (kind, shape) in TYPES {
        add(
            kind,
            &format!(
                "settings: {{ ticks: setting(array(any()), []) }}, outputs: {{ out: {shape} }},
                execute: ({{ ticks }}) => ({{ out: ticks[Math.min(performance.now(), ticks.length - 1)] }})"
            ),
        );
    }
    engine
}

impl Lab {
    fn new(nodes: Value) -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let live = engine(&folder).live(&every_ms(nodes)).unwrap();
        Self {
            folder,
            live,
            next: 0,
        }
    }

    fn step(&mut self) -> &mut Self {
        let time = Duration::from_millis(self.next);
        while self.live.advance_to(time, 1).unwrap().pending {
            assert!(self.live.settle(Duration::from_secs(5)).unwrap());
        }
        self.next += 1;
        self
    }

    fn refresh(&mut self) {
        let ids: Vec<String> = self.live.interfaces().keys().cloned().collect();
        let time = Duration::from_millis(self.next - 1);
        self.live.refresh_at(&ids, time).unwrap();
    }

    fn see(&mut self, node: &str, port: &str) -> Value {
        self.refresh();
        self.live.results()[node][port].clone()
    }

    fn error(&mut self, node: &str) -> Option<String> {
        self.refresh();
        let error = self.live.errors().get(node)?;
        Some(error.lines().next().unwrap().to_owned())
    }

    fn ticks(&mut self, count: usize, node: &str, port: &str) -> Vec<Value> {
        (0..count).map(|_| self.step().see(node, port)).collect()
    }

    fn log(&self) -> String {
        fs::read_to_string(self.folder.path().join("log")).unwrap_or_default()
    }

    fn shape(&self, node: &str, port: &str) -> Value {
        serde_json::to_value(&self.live.interfaces()[node].outputs[port]).unwrap()
    }
}

#[test]
fn a_port_for_one_runs_its_node_once_per_item_and_a_port_for_a_list_takes_it_whole() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3]]}},
        "one": {"kind": "number", "settings": {"ticks": [10]}},
        "double": {"kind": "double", "inputs": {"x": "source.out"}},
        "add": {"kind": "add", "inputs": {"a": "double.y", "b": "one.out"}},
        "sum": {"kind": "sum", "inputs": {"list": "add.y"}}
    }));
    lab.step();
    assert_eq!(lab.see("double", "y"), json!([2, 4, 6]));
    assert_eq!(lab.see("add", "y"), json!([12, 14, 16]));
    assert_eq!(lab.see("sum", "y"), json!(42));
    assert_eq!(
        lab.shape("add", "y"),
        json!({"type": "array", "items": {"type": "number"}})
    );
    assert_eq!(lab.shape("sum", "y"), json!({"type": "number"}));
}

#[test]
fn a_single_thing_at_a_port_for_a_list_is_a_list_of_one() {
    let mut lab = Lab::new(json!({
        "one": {"kind": "number", "settings": {"ticks": [4, null, 5]}},
        "word": {"kind": "word", "settings": {"ticks": ["abc"]}},
        "three": {"kind": "three", "settings": {"ticks": [[1, 2, 3]]}},
        "row": {"kind": "numbers", "settings": {"ticks": [[1, 2]]}},
        "grid": {"kind": "grid", "settings": {"ticks": [[[1, 2], [3]]]}},
        "points": {"kind": "points", "settings": {"ticks": [[[1, 2, 3]]]}},
        "any": {"kind": "rows", "settings": {"ticks": [4, [1, 2], null, "x"]}},
        "mixed": {"kind": "mixed", "settings": {"ticks": [6, [1, 2], null]}},
        "sum": {"kind": "sum", "inputs": {"list": "one.out"}},
        "parts": {"kind": "sum", "inputs": {"list": "three.out"}},
        "rows": {"kind": "sum", "inputs": {"list": "grid.out"}},
        "loose": {"kind": "sum", "inputs": {"list": "any.out"}},
        "either": {"kind": "sum", "inputs": {"list": "mixed.out"}},
        "text": {"kind": "many", "inputs": {"list": "word.out"}},
        "vector": {"kind": "many", "inputs": {"list": "three.out"}},
        "list": {"kind": "many", "inputs": {"list": "row.out"}},
        "lists": {"kind": "many", "inputs": {"list": "grid.out"}},
        "vectors": {"kind": "many", "inputs": {"list": "points.out"}},
        "nest": {"kind": "nest", "inputs": {"list": "row.out"}},
        "nests": {"kind": "nest", "inputs": {"list": "grid.out"}},
        "unknown": {"kind": "many", "inputs": {"list": "any.out"}}
    }));
    let vector = json!({"type": "vector", "items": {"type": "number"}, "length": 3});
    let alone = json!({"type": "array", "items": vector, "length": 1});
    assert_eq!(lab.shape("vector", "list"), alone);
    assert_eq!(
        lab.shape("text", "list"),
        json!({"type": "array", "items": {"type": "string"}, "length": 1})
    );
    lab.step();
    for (node, port, value) in [
        ("sum", "y", json!(4)),
        ("parts", "y", json!(6)),
        ("rows", "y", json!([3, 3])),
        ("loose", "y", json!(4)),
        ("either", "y", json!(6)),
        ("text", "list", json!(["abc"])),
        ("vector", "list", json!([[1, 2, 3]])),
        ("list", "list", json!([1, 2])),
        ("lists", "list", json!([[1, 2], [3]])),
        ("vectors", "list", json!([[1, 2, 3]])),
        ("nest", "list", json!([[1, 2]])),
        ("nests", "list", json!([[1, 2], [3]])),
        ("unknown", "list", json!([4])),
    ] {
        assert_eq!(lab.see(node, port), value, "{node}");
    }
    lab.step();
    assert_eq!(lab.see("sum", "y"), Value::Null);
    assert_eq!(lab.see("loose", "y"), json!(3));
    assert_eq!(lab.see("either", "y"), json!(3));
    assert_eq!(lab.see("unknown", "list"), json!([1, 2]));
    lab.step();
    assert_eq!(lab.see("sum", "y"), json!(5));
    assert_eq!(lab.see("either", "y"), Value::Null);
    assert_eq!(lab.see("unknown", "list"), Value::Null);
    let error = lab.step().error("loose").unwrap();
    assert!(error.contains("a list of numbers, but text"), "{error}");
}

#[test]
fn lists_that_meet_must_be_equally_long() {
    let mut lab = Lab::new(json!({
        "a": {"kind": "numbers", "settings": {"ticks": [[1, 2], [1, 2, 3], [1]]}},
        "b": {"kind": "numbers", "settings": {"ticks": [[5, 6]]}},
        "add": {"kind": "add", "inputs": {"a": "a.out", "b": "b.out"}}
    }));
    assert_eq!(lab.step().see("add", "y"), json!([6, 8]));
    assert_eq!(lab.step().see("add", "y"), Value::Null);
    let error = lab.error("add").unwrap();
    assert!(error.contains("A has 3 items, but B has 2"), "{error}");
    lab.step();
    let error = lab.error("add").unwrap();
    assert!(error.contains("A has 1 item, but B has 2"), "{error}");
}

#[test]
fn vectors_stay_whole_and_lists_of_lists_run_the_outer_list_first() {
    let mut lab = Lab::new(json!({
        "three": {"kind": "three", "settings": {"ticks": [[2, 3, 6]]}},
        "points": {"kind": "points", "settings": {"ticks": [[[2, 3, 6], [0, 3, 4]]]}},
        "numbers": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3]]}},
        "grid": {"kind": "grid", "settings": {"ticks": [[[1, 2], [], [3]]]}},
        "norm": {"kind": "norm", "inputs": {"v": "three.out"}},
        "norms": {"kind": "norm", "inputs": {"v": "points.out"}},
        "whole": {"kind": "either", "inputs": {"v": "three.out"}},
        "each": {"kind": "either", "inputs": {"v": "numbers.out"}},
        "double": {"kind": "double", "inputs": {"x": "grid.out"}},
        "sums": {"kind": "sum", "inputs": {"list": "grid.out"}},
        "add": {"kind": "add", "inputs": {"a": "grid.out", "b": "row.out"}},
        "row": {"kind": "numbers", "settings": {"ticks": [[10, 20, 30]]}},
        "moved": {"kind": "add", "inputs": {"a": "points.out", "b": "three.out"}},
        "scaled": {"kind": "add", "inputs": {"a": "three.out", "b": "row.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("norm", "y"), json!(7));
    assert_eq!(lab.see("norms", "y"), json!([7, 5]));
    assert_eq!(lab.see("whole", "y"), json!("vector"));
    assert_eq!(lab.see("each", "y"), json!(["number", "number", "number"]));
    assert_eq!(lab.see("double", "y"), json!([[2, 4], [], [6]]));
    assert_eq!(lab.see("sums", "y"), json!([3, 0, 3]));
    let shape = lab.shape("double", "y");
    assert_eq!(
        shape,
        json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}}})
    );
    assert_eq!(lab.see("add", "y"), json!([[11, 12], [], [33]]));
    assert_eq!(lab.see("moved", "y"), json!([[4, 6, 12], [2, 6, 10]]));
    let vector = json!({"type": "vector", "items": {"type": "number"}, "length": 3});
    assert_eq!(
        lab.shape("moved", "y"),
        json!({"type": "array", "items": vector})
    );
    assert_eq!(
        lab.see("scaled", "y"),
        json!([[12, 13, 16], [22, 23, 26], [32, 33, 36]])
    );
}

#[test]
fn a_port_for_two_numbers_leaves_the_third_of_a_place_out() {
    let many: Vec<_> = (0..100).map(|i| json!([i, i + 1, 9])).collect();
    let flat: Vec<_> = (0..100).map(|i| json!([i, i + 1])).collect();
    let mut lab = Lab::new(json!({
        "three": {"kind": "three", "settings": {"ticks": [[1, 2, 3]]}},
        "points": {"kind": "points", "settings": {"ticks": [[[1, 2, 3], [4, 5, 6]]]}},
        "many": {"kind": "points", "settings": {"ticks": [many]}},
        "any": {"kind": "rows", "settings": {"ticks": [[1, 2, 3]]}},
        "color": {"kind": "tint", "settings": {"ticks": [[1, 0, 0, 1]]}},
        "one": {"kind": "place", "inputs": {"at": "three.out"}},
        "each": {"kind": "place", "inputs": {"at": "points.out"}},
        "long": {"kind": "place", "inputs": {"at": "many.out"}},
        "loose": {"kind": "place", "inputs": {"at": "any.out"}},
        "sole": {"kind": "spots", "inputs": {"list": "three.out"}},
        "list": {"kind": "spots", "inputs": {"list": "points.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("one", "at"), json!([1, 2]));
    assert_eq!(lab.see("each", "at"), json!([[1, 2], [4, 5]]));
    assert_eq!(lab.see("long", "at"), json!(flat));
    assert_eq!(lab.see("loose", "at"), json!([1, 2]));
    assert_eq!(lab.see("sole", "list"), json!([[1, 2]]));
    assert_eq!(lab.see("list", "list"), json!([[1, 2], [4, 5]]));
    let two: Shape =
        serde_json::from_value(json!({"type": "vector", "items": {"type": "number"}, "length": 2}))
            .unwrap();
    assert!(two.takes(&lab.live.interfaces()["three"].outputs["out"]));
    assert!(!two.accepts(&lab.live.interfaces()["color"].outputs["out"]));
}

#[test]
fn a_yes_or_no_counts_as_a_number_and_a_number_is_written_as_text() {
    let mut lab = Lab::new(json!({
        "on": {"kind": "flags", "settings": {"ticks": [[true, false]]}},
        "size": {"kind": "number", "settings": {"ticks": [37.7749295, null]}},
        "sizes": {"kind": "numbers", "settings": {"ticks": [[1, 0.25]]}},
        "yes": {"kind": "rows", "settings": {"ticks": [true]}},
        "half": {"kind": "rows", "settings": {"ticks": [0.1 + 0.2]}},
        "part": {"kind": "gate", "inputs": {"x": "on.out", "open": "on.out"}},
        "count": {"kind": "double", "inputs": {"x": "on.out"}},
        "rest": {"kind": "double", "inputs": {"x": "part.y"}},
        "bit": {"kind": "double", "inputs": {"x": "yes.out"}},
        "kind": {"kind": "either", "inputs": {"v": "yes.out"}},
        "word": {"kind": "say", "inputs": {"x": "size.out"}},
        "words": {"kind": "say", "inputs": {"x": "sizes.out"}},
        "loose": {"kind": "say", "inputs": {"x": "half.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("word", "y"), "37.7749295");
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
    assert_eq!(lab.see("count", "y"), json!([2, 0]));
    assert_eq!(lab.see("rest", "y"), json!([2, null]));
    assert_eq!(lab.see("bit", "y"), 2);
    assert_eq!(lab.see("kind", "y"), "number");
    assert_eq!(lab.see("words", "y"), json!(["1", "0.25"]));
    assert_eq!(lab.see("loose", "y"), "0.30000000000000004");
    assert_eq!(lab.step().see("word", "y"), Value::Null);
    let shape = |kind| serde_json::from_value::<Shape>(kind).unwrap();
    let [flag, number, text] =
        ["boolean", "number", "string"].map(|kind| shape(json!({"type": kind})));
    let either = shape(json!({"type": "union", "union": [{"type": "string"}, {"type": "number"}]}));
    assert!(number.rewrites(&flag) && text.rewrites(&number) && !either.rewrites(&number));
    assert!(!text.takes(&flag) && !number.takes(&text) && !flag.takes(&number));
}

#[test]
fn a_port_for_anything_goes_along_when_another_port_runs_the_node_per_item() {
    let mut lab = Lab::new(json!({
        "words": {"kind": "words", "settings": {"ticks": [["a", "b"]]}},
        "three": {"kind": "three", "settings": {"ticks": [[1, 2, 3]]}},
        "on": {"kind": "flags", "settings": {"ticks": [[true, false]]}},
        "whole": {"kind": "gate", "inputs": {"x": "words.out"}},
        "each": {"kind": "gate", "inputs": {"x": "words.out", "open": "on.out"}},
        "shared": {"kind": "gate", "inputs": {"x": "three.out", "open": "on.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("whole", "y"), json!(["a", "b"]));
    assert_eq!(lab.see("each", "y"), json!(["a", null]));
    assert_eq!(lab.see("shared", "y"), json!([[1, 2, 3], null]));
}

#[test]
fn a_port_for_one_of_any_type_takes_the_items_of_a_list() {
    let mut lab = Lab::new(json!({
        "words": {"kind": "words", "settings": {"ticks": [["a", "b"]]}},
        "points": {"kind": "points", "settings": {"ticks": [[[1, 2, 3], [3, 2, 1]]]}},
        "three": {"kind": "three", "settings": {"ticks": [[1, 2, 3]]}},
        "grid": {"kind": "grid", "settings": {"ticks": [[[1, 2], [3]]]}},
        "x": {"kind": "number", "settings": {"ticks": [1]}},
        "loose": {"kind": "loose", "inputs": {"x": "words.out"}},
        "empty": {"kind": "same", "inputs": {"a": "words.out"}},
        "point": {"kind": "same", "inputs": {"a": "points.out", "b": "three.out"}},
        "cell": {"kind": "same", "inputs": {"a": "grid.out", "b": "x.out"}},
        "unknown": {"kind": "same", "inputs": {"a": "loose.y", "b": "words.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("empty", "y"), json!([false, false]));
    assert_eq!(lab.see("point", "y"), json!([true, false]));
    assert_eq!(lab.see("cell", "y"), json!([[true, false], [false]]));
    assert_eq!(lab.see("unknown", "y"), json!([false, false]));
}

#[test]
fn three_numbers_are_one_value_as_a_vector_and_three_items_as_a_list() {
    let mut lab = Lab::new(json!({
        "three": {"kind": "three", "settings": {"ticks": [[1, 2, 3]]}},
        "trio": {"kind": "trio", "settings": {"ticks": [[1, 2, 3]]}},
        "on": {"kind": "flags", "settings": {"ticks": [[true, false, true]]}},
        "part": {"kind": "double", "inputs": {"x": "three.out"}},
        "each": {"kind": "double", "inputs": {"x": "trio.out"}},
        "vector": {"kind": "gate", "inputs": {"x": "part.y", "open": "on.out"}},
        "list": {"kind": "gate", "inputs": {"x": "each.y", "open": "on.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("list", "y"), json!([2, null, 6]));
    let whole = json!([2, 4, 6]);
    assert_eq!(lab.see("vector", "y"), json!([whole, null, whole]));
}

#[test]
fn an_empty_list_gives_an_empty_list_and_no_list_gives_nothing() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[], null, [4]]}},
        "double": {"kind": "double", "inputs": {"x": "source.out"}},
        "sum": {"kind": "sum", "inputs": {"list": "double.y"}}
    }));
    assert_eq!(
        lab.ticks(3, "double", "y"),
        [json!([]), Value::Null, json!([8])]
    );
}

#[test]
fn memory_belongs_to_a_position_or_to_an_id() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2], [1, 2, 3], null, [1], [1, 1]]}},
        "total": {"kind": "total", "inputs": {"x": "source.out"}}
    }));
    assert_eq!(
        lab.ticks(5, "total", "y"),
        [
            json!([1, 2]),
            json!([2, 4, 3]),
            json!([2, 4, 3]),
            json!([3]),
            json!([4, 1])
        ]
    );
    let item = |id: &str, x: u32| json!({"id": id, "x": x});
    let (a, b, c) = (item("a", 1), item("b", 10), item("c", 100));
    let mut lab = Lab::new(json!({
        "source": {"kind": "records", "settings": {"ticks": [[a, b], [c, b, a], [a], [a, b], [a, a]]}},
        "tally": {"kind": "tally", "inputs": {"item": "source.out"}}
    }));
    assert_eq!(
        lab.ticks(5, "tally", "y"),
        [
            json!([1, 10]),
            json!([100, 20, 2]),
            json!([3]),
            json!([4, 10]),
            json!([5, 11])
        ]
    );
}

#[test]
fn memory_survives_an_edit_and_goes_when_the_list_becomes_one_value() {
    let mut nodes = json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2]]}},
        "one": {"kind": "number", "settings": {"ticks": [5]}},
        "total": {"kind": "total", "inputs": {"x": "source.out"}},
        "add": {"kind": "add", "inputs": {"a": "total.y"}}
    });
    let mut lab = Lab::new(nodes.clone());
    lab.step().step();
    let mut next = nodes.clone();
    next["add"]["settings"] = json!({"b": 7});
    lab.live.update(&every_ms(next)).unwrap();
    assert_eq!(lab.step().see("add", "y"), json!([10, 13]));
    nodes["total"]["inputs"]["x"] = "one.out".into();
    lab.live.update(&every_ms(nodes)).unwrap();
    assert_eq!(lab.step().see("total", "y"), json!(5));
}

#[test]
fn a_node_reacts_when_one_of_its_lists_goes_and_comes_back() {
    let mut lab = Lab::new(json!({
        "stays": {"kind": "numbers", "settings": {"ticks": [[1, 2]]}},
        "goes": {"kind": "numbers", "settings": {"ticks": [[3, 4], null, [3, 5]]}},
        "add": {"kind": "add", "inputs": {"a": "stays.out", "b": "goes.out"}}
    }));
    assert_eq!(
        lab.ticks(3, "add", "y"),
        [json!([4, 6]), json!([null, null]), json!([4, 7])]
    );
}

#[test]
fn a_node_at_rest_runs_again_only_for_what_changed() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "number", "settings": {"ticks": [1, 1, 5, 5, 5, 2, 2]}},
        "idle": {"kind": "idle", "inputs": {"x": "source.out"}}
    }));
    lab.ticks(7, "idle", "y");
    assert_eq!(lab.log(), "1 5 5 5 2 ");
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2], [1, 2], [1, 5], [1, 5], [3, 1], null, null]}},
        "idle": {"kind": "idle", "inputs": {"x": "source.out"}}
    }));
    let seen = lab.ticks(7, "idle", "y");
    assert_eq!(seen[3..5], [json!([1, 5]), json!([3, 1])]);
    assert_eq!(seen[6], json!(null));
    assert_eq!(lab.log(), "1 2 5 5 3 1 ");
}

#[test]
fn a_node_that_only_remembers_runs_when_its_input_changes() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "number", "settings": {"ticks": [1, 1, 5, 5]}},
        "runs": {"kind": "runs", "inputs": {"x": "source.out"}}
    }));
    assert_eq!(lab.ticks(4, "runs", "y"), [1, 1, 2, 2]);
}

#[test]
fn the_inputs_of_a_group_arrive_as_a_list() {
    let mut lab = Lab::new(json!({
        "one": {"kind": "number", "settings": {"ticks": [1, 5]}},
        "two": {"kind": "number", "settings": {"ticks": [2]}},
        "many": {"kind": "numbers", "settings": {"ticks": [[3, 4]]}},
        "whole": {"kind": "terms", "inputs": {"term0": "one.out", "term2": "two.out"}},
        "items": {"kind": "terms", "inputs": {"term0": "many.out", "term2": "two.out"}}
    }));
    let first = r#"[[1,2],null,false,["term0","term2"]]"#;
    let next = r#"[[5,2],[1,2],true,["term0","term2"]]"#;
    let still = r#"[[5,2],[5,2],false,["term0","term2"]]"#;
    assert_eq!(lab.ticks(3, "whole", "y"), [first, next, still]);
    let items = [3, 4].map(|n| format!(r#"[[{n},2],[{n},2],false,["term0","term2"]]"#));
    assert_eq!(lab.see("items", "y"), json!(items));
}

#[test]
fn a_node_with_memory_goes_on_when_its_list_goes() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[3, 4], null]}},
        "later": {"kind": "later", "inputs": {"x": "source.out"}}
    }));
    let none = json!([null, null]);
    assert_eq!(
        lab.ticks(4, "later", "y"),
        [none.clone(), none.clone(), json!([3, 4]), none.clone()]
    );
    let gone = json!({
        "source": {"kind": "numbers", "settings": {"ticks": [null]}},
        "later": {"kind": "later", "inputs": {"x": "source.out"}}
    });
    lab.live.update(&every_ms(gone)).unwrap();
    assert_eq!(lab.step().see("later", "y"), none);
    lab.live.reset().unwrap();
    lab.next = 0;
    assert_eq!(lab.step().see("later", "y"), Value::Null);
}

#[test]
fn an_item_that_fails_leaves_a_hole_and_the_others_go_on() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, -2, 3, -4], [1, 2, 3, -4], [1, 2, 3, 4]]}},
        "strict": {"kind": "strict", "inputs": {"x": "source.out"}},
        "double": {"kind": "double", "inputs": {"x": "strict.y"}},
        "sum": {"kind": "sum", "inputs": {"list": "strict.y"}},
        "length": {"kind": "length", "inputs": {"list": "pass.y"}},
        "pass": {"kind": "pass", "inputs": {"x": "strict.y"}}
    }));
    lab.step();
    assert_eq!(lab.see("double", "y"), json!([2, null, 6, null]));
    assert_eq!(lab.see("sum", "y"), json!(4));
    assert_eq!(lab.see("length", "y"), json!(4));
    let error = lab.error("strict").unwrap();
    assert!(
        error.starts_with("Item 1: ") && error.contains("below zero: -2"),
        "{error}"
    );
    lab.step();
    let error = lab.error("strict").unwrap();
    assert!(
        error.starts_with("Item 3: ") && error.contains("below zero: -4"),
        "{error}"
    );
    lab.step();
    assert_eq!(lab.error("strict"), None);
    assert_eq!(lab.see("sum", "y"), json!(10));
}

#[test]
fn a_node_decides_what_an_empty_item_means() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, -2, 3]]}},
        "strict": {"kind": "strict", "inputs": {"x": "source.out"}},
        "plus": {"kind": "plus", "inputs": {"a": "strict.y"}},
        "gaps": {"kind": "gaps", "inputs": {"list": "strict.y"}},
        "after": {"kind": "plus", "inputs": {"a": "gaps.list"}},
        "sum": {"kind": "sum", "inputs": {"list": "gaps.list"}},
        "nothing": {"kind": "numbers", "settings": {"ticks": [null]}},
        "none": {"kind": "plus", "inputs": {"a": "nothing.out"}}
    }));
    lab.step();
    assert_eq!(lab.see("plus", "y"), json!([1, 0, 3]));
    assert_eq!(lab.see("gaps", "list"), json!([1, null, 0, 3]));
    assert_eq!(lab.see("after", "y"), json!([1, 0, 0, 3]));
    assert_eq!(lab.see("sum", "y"), json!(4));
    assert_eq!(lab.see("none", "y"), Value::Null);
}

#[test]
fn only_the_items_that_changed_run_again() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3], [1, 5, 3], [1, 5, 3, 4], [1, 5]]}},
        "by": {"kind": "number", "settings": {"ticks": [1, 1, 1, 1, 2]}},
        "log": {"kind": "log", "inputs": {"x": "source.out", "by": "by.out"}}
    }));
    lab.ticks(5, "log", "y");
    assert_eq!(lab.log(), "1 2 3 5 4 1 5 ");
    assert_eq!(lab.see("log", "y"), json!([2, 10]));
}

#[test]
fn a_saved_state_is_copied_once_and_can_not_be_changed() {
    for (kind, list) in [
        ("numbers", json!([1, 2])),
        ("points", json!([[1, 2, 3]])),
        ("numbers", json!(vec![7; 100])),
    ] {
        let mut lab = Lab::new(json!({
            "source": {"kind": kind, "settings": {"ticks": [list]}},
            "keep": {"kind": "keep", "inputs": {"x": "source.out"}}
        }));
        let seen = lab.ticks(4, "keep", "y");
        assert_eq!(lab.error("keep"), None);
        let n = list.as_array().unwrap().len();
        assert_eq!(seen[3], format!("[{n},{n},{n},{n}]{n}"));
    }
}

#[test]
fn a_background_node_works_through_the_items_that_changed() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3], [1, 7, 3]]}},
        "slow": {"kind": "slow", "inputs": {"x": "source.out"}},
        "double": {"kind": "double", "inputs": {"x": "slow.y"}}
    }));
    until(|| {
        lab.live.settle(Duration::from_millis(50)).unwrap();
        lab.step().see("double", "y") == json!([4, 28, 12])
    });
    assert_eq!(lab.log(), "1 2 3 7 ");
}

#[test]
fn a_background_node_works_through_its_items_during_a_pause() {
    let nodes = |to: Value| {
        json!({
            "source": {"kind":"set","settings":{"to":to}},
            "slow": {"kind":"slow","inputs":{"x":"source.out"}},
            "double": {"kind":"double","inputs":{"x":"slow.y"}}
        })
    };
    let mut lab = Lab::new(nodes(json!([1, 2, 3])));
    lab.step();
    for (to, seen) in [
        (json!([1, 2, 3]), json!([4, 8, 12])),
        (json!([1, 7, 3]), json!([4, 28, 12])),
    ] {
        lab.live.update(&every_ms(nodes(to))).unwrap();
        until(|| {
            lab.live.settle(Duration::from_millis(50)).unwrap();
            let progress = lab.live.advance_to(Duration::ZERO, 1).unwrap();
            assert_eq!(progress.tick, Some(0));
            lab.see("double", "y") == seen
        });
    }
    assert_eq!(lab.log(), "1 2 3 7 ");
}

#[test]
fn a_writer_sends_each_changed_item_once() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3], [1, 7, 3]]}},
        "send": {"kind": "send", "inputs": {"x": "source.out"}}
    }));
    lab.step().step();
    until(|| {
        lab.live.settle(Duration::from_millis(5)).unwrap();
        lab.refresh();
        lab.log() == "1 2 3 7 "
    });
}

#[test]
fn a_card_shows_one_item_and_can_read_them_all() {
    let mut lab = Lab::new(json!({
        "source": {"kind": "numbers", "settings": {"ticks": [[1, 2, 3]]}},
        "face": {"kind": "face", "inputs": {"x": "source.out"}},
        "alone": {"kind": "face", "settings": {}},
        "none": {"kind": "numbers", "settings": {"ticks": [null]}},
        "bare": {"kind": "face", "inputs": {"x": "none.out"}},
        "rows": {"kind": "grid", "settings": {"ticks": [[[1, 2], [3, 4, 5]]]}},
        "deep": {"kind": "face", "inputs": {"x": "rows.out"}},
        "more": {"kind": "numbers", "settings": {"ticks": [(1..=100).collect::<Vec<_>>()]}},
        "wide": {"kind": "face", "inputs": {"x": "more.out"}},
        "sum": {"kind": "sum", "inputs": {"list": "source.out"}}
    }));
    lab.step();
    let mut presenter = Presenter::default();
    let mut card = |picks: &[usize], id: &str| {
        lab.live.pick(picks.to_vec());
        let show = lab.live.prepare_preview(&[id.into()], None, false);
        show(&mut presenter).unwrap().displays[id].clone()
    };
    for (id, picks, item, text) in [
        ("face", vec![0], json!([[0, 3]]), "1 to 2, 1 of 1-2 2-4 3-6"),
        ("face", vec![2], json!([[2, 3]]), "3 to 6, 3 of 1-2 2-4 3-6"),
        ("face", vec![9], json!([[2, 3]]), "3 to 6, 3 of 1-2 2-4 3-6"),
        (
            "deep",
            vec![1, 1],
            json!([[1, 2], [1, 3]]),
            "4 to 8, 4 of 1-2 2-4 3-6 4-8 5-10",
        ),
        (
            "wide",
            vec![98],
            json!([[98, 100]]),
            "99 to 198, 99 of 1-2 2-4 3-6",
        ),
        ("alone", vec![0], json!(null), "null to 0, 1 of null-0"),
        ("bare", vec![0], json!([[0, 0]]), "null to null, 1 of "),
    ] {
        let card = card(&picks, id);
        assert_eq!(card["item"], item);
        assert!(card["card"].to_string().contains(text), "{card}");
    }
    assert_eq!(card(&[0], "source")["counts"], json!([{}, {"out": 3}]));
    assert_eq!(card(&[0], "sum")["counts"], json!([{"list": 3}, {}]));
}

#[test]
fn a_card_starts_empty_when_its_one_value_becomes_a_list_or_the_other_way_round() {
    let feeds = [
        ("number", json!(7)),
        ("numbers", json!([1, 2])),
        ("grid", json!([[1, 2], [3]])),
    ];
    let nodes = |i: usize| {
        json!({
            "source": {"kind":feeds[i].0,"settings":{"ticks":[feeds[i].1]}},
            "face": {"kind":"face","inputs":{"x":"source.out"}}
        })
    };
    let mut lab = Lab::new(nodes(0));
    let mut from = 0;
    for to in [0, 1, 1, 2, 2, 0, 2, 1, 0] {
        lab.step().refresh();
        let next = every_ms(nodes(to));
        lab.live.update(&next).unwrap();
        let show = lab.live.prepare_preview(&["face".into()], None, true);
        let frame = show(&mut Presenter::default()).unwrap();
        let card = frame.displays["face"].to_string();
        assert_eq!(card.contains("null to null"), from != to, "{card}");
        from = to;
    }
}

#[test]
fn a_list_of_the_wrong_items_is_refused_by_what_the_items_are() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let graph = every_ms(json!({
        "source": {"kind": "words", "settings": {"ticks": [["a"]]}},
        "double": {"kind": "double", "inputs": {"x": "source.out"}}
    }));
    let error = engine(&folder).check(&graph).unwrap_err().to_string();
    let said = "double: x takes a number, not texts.";
    assert_eq!(error, said);
}

#[test]
fn a_long_list_gives_what_a_short_one_gives() {
    let first = |count: usize| {
        let numbers = |tick: i64| -> Vec<i64> { (0..count as i64).map(|i| i % 3 - tick).collect() };
        let points =
            |tick: i64| -> Vec<[i64; 3]> { numbers(tick).iter().map(|n| [*n, 0, 2]).collect() };
        let late = |tick: i64| -> Vec<i64> {
            let item = |i: i64| if tick > 0 { i % 3 - 1 } else { i / 70 };
            (0..count as i64).map(item).collect()
        };
        let rows = |tick: i64| -> Vec<Value> {
            let cell = |i: i64, value: Value| if i % 3 == 1 { Value::Null } else { value };
            (0..count as i64).map(|i| json!({"name": cell(i, json!("a")), "n": cell(i + tick, json!(i % 3)), "ok": i % 3 == 0})).collect()
        };
        let deep = |tick: i64| -> Vec<Value> {
            let item = |i: i64| match i % 3 {
                0 => json!({"id": i % 3, "at": [tick, 1]}),
                1 => json!({"id": i % 3, "at": null, "more": {"name": "a", "tags": []}}),
                _ => {
                    json!({"id": i % 3, "at": [1, tick], "more": {"name": "b", "tags": ["c", "d"]}})
                }
            };
            (0..count as i64).map(item).collect()
        };
        let some = |i: i64, tick: i64| {
            if i % 3 == 0 {
                tick / 2 * 3 - 2
            } else {
                i % 3 - 1
            }
        };
        let parts = |tick: i64| -> Vec<i64> { (0..count as i64).map(|i| some(i, tick)).collect() };
        let named = |tick: i64| -> Vec<Value> {
            let ids = (0..count as i64).map(|i| (i + tick) % count as i64);
            ids.map(|id| json!({"id": format!("s{id}"), "x": some(id, tick)}))
                .collect()
        };
        let mut lab = Lab::new(json!({
            "parts": {"kind": "numbers", "settings": {"ticks": [parts(0), parts(1), parts(2), parts(3)]}},
            "some": {"kind": "tag", "inputs": {"x": "parts.out"}},
            "twice": {"kind": "double", "inputs": {"x": "parts.out"}},
            "named": {"kind": "records", "settings": {"ticks": [named(0), named(1), named(2), named(3)]}},
            "tally": {"kind": "tally", "inputs": {"item": "named.out"}},
            "rows": {"kind": "rows", "settings": {"ticks": [rows(0), rows(1), rows(1)]}},
            "cells": {"kind": "cells", "inputs": {"rows": "rows.out"}},
            "same": {"kind": "pass", "inputs": {"x": "rows.out"}},
            "deep": {"kind": "deep", "settings": {"ticks": [deep(0), deep(1), deep(1)]}},
            "loose": {"kind": "loose", "inputs": {"x": "deep.out"}},
            "trim": {"kind": "trim", "inputs": {"list": "loose.y"}},
            "away": {"kind": "away", "inputs": {"list": "loose.y"}},
            "break": {"kind": "break", "inputs": {"list": "deep.out"}},
            "source": {"kind": "numbers", "settings": {"ticks": [numbers(0), numbers(1), numbers(1)]}},
            "at": {"kind": "points", "settings": {"ticks": [points(0), points(1), points(1)]}},
            "runs": {"kind": "runs", "inputs": {"x": "source.out"}},
            "age": {"kind": "age", "inputs": {"x": "source.out"}},
            "strict": {"kind": "strict", "inputs": {"x": "source.out"}},
            "double": {"kind": "double", "inputs": {"x": "strict.y"}},
            "flip": {"kind": "flip", "inputs": {"v": "at.out"}},
            "norm": {"kind": "norm", "inputs": {"v": "flip.v"}},
            "later": {"kind": "later", "inputs": {"x": "source.out"}},
            "slow": {"kind": "slow", "inputs": {"x": "source.out"}},
            "before": {"kind": "before", "inputs": {"x": "double.y"}},
            "back": {"kind": "before", "inputs": {"x": "at.out"}},
            "pass": {"kind": "pass", "inputs": {"x": "flip.v"}},
            "spoil": {"kind": "spoil", "inputs": {"list": "at.out"}},
            "tag": {"kind": "tag", "inputs": {"x": "source.out"}},
            "recall": {"kind": "recall", "inputs": {"x": "source.out"}},
            "kind": {"kind": "kind", "inputs": {"x": "late.out"}},
            "wrap": {"kind": "wrap", "inputs": {"x": "source.out"}},
            "peek": {"kind": "peek", "inputs": {"x": "away.list"}},
            "fussy": {"kind": "fussy", "inputs": {"x": "away.list"}},
            "late": {"kind": "numbers", "settings": {"ticks": [late(0), late(1), late(2)]}}
        }));
        let mut seen = Vec::new();
        for _ in 0..6 {
            lab.step();
            lab.live.settle(Duration::from_secs(5)).unwrap();
            for (node, port) in [
                ("double", "y"),
                ("flip", "v"),
                ("norm", "y"),
                ("later", "y"),
                ("before", "y"),
                ("back", "y"),
                ("pass", "y"),
                ("at", "out"),
                ("recall", "y"),
                ("tag", "name"),
                ("tag", "spot"),
                ("cells", "name"),
                ("cells", "n"),
                ("same", "y"),
                ("some", "name"),
                ("some", "spot"),
                ("twice", "y"),
                ("tally", "y"),
                ("deep", "out"),
                ("trim", "list"),
                ("away", "list"),
                ("kind", "y"),
                ("wrap", "y"),
                ("wrap", "any"),
                ("peek", "y"),
                ("fussy", "y"),
                ("runs", "y"),
                ("age", "y"),
            ] {
                let mut value = lab.see(node, port);
                if let Value::Array(items) = &mut value {
                    assert_eq!(items.len(), count);
                    items.truncate(3);
                }
                seen.push(value);
            }
            seen.push(json!(lab.error("fussy")));
        }
        for node in ["spoil", "break"] {
            let error = lab.error(node).unwrap();
            assert!(error.contains("readonly"), "{error}");
        }
        let mut slow = lab.see("slow", "y");
        slow.as_array_mut().unwrap().truncate(3);
        seen.push(slow);
        seen
    };
    let short = first(3);
    assert!(short.contains(&json!([null, 0, 2])), "{short:?}");
    assert_eq!(first(99), short);
}
