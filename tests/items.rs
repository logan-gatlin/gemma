use crate::patience::until;
use gemma::{Connection, Endpoint, Engine, Graph, LiveGraph, Presenter, Shape};
use serde_json::{Value, json};
use std::{fs, time::Duration};

const NODES: &[(&str, &str)] = &[
    ("double", "inputs: { x: number() }, outputs: { y: number() }, execute: ({ inputs: { x } }) => x === null ? null : { y: x * 2 }"),
    ("add", "inputs: { a: number(), b: input(number(), 100) }, outputs: { y: number() },
        execute: ({ inputs: { a, b } }) => a === null || b === null ? null : { y: a + b }"),
    ("plus", "inputs: { a: number(), b: number() }, outputs: { y: number() },
        execute: ({ inputs: { a, b } }) => ({ y: (a ?? 0) + (b ?? 0) })"),
    ("sum", "inputs: { list: array(number()) }, outputs: { y: number() },
        execute: ({ inputs: { list } }) => list === null ? null : { y: list.reduce((a, b) => a + b, 0) }"),
    ("length", "inputs: { list: any() }, outputs: { y: number() },
        execute: ({ inputs: { list } }) => ({ y: list?.length ?? -1 })"),
    ("norm", "inputs: { v: vector(3) }, outputs: { y: number() },
        execute: ({ inputs: { v } }) => v === null ? null : { y: Math.hypot(...v) }"),
    ("either", "inputs: { v: union(number(), vector(3)) }, outputs: { y: string() },
        execute: ({ inputs: { v } }) => ({ y: v === null ? 'none' : typeof v === 'number' ? 'number' : 'vector' })"),
    ("place", "inputs: { at: input(vector(2), [1, 2]) }, outputs: { at: vector(2) },
        execute: ({ inputs: { at } }) => ({ at })"),
    ("total", "remembers: true, everyTick: true, inputs: { x: number() }, outputs: { y: number() },
        execute: ({ inputs: { x }, previous }) => ({ y: (previous?.outputs.y ?? 0) + (x ?? 0) })"),
    ("tally", "remembers: true, everyTick: true, inputs: { item: struct({ id: any(), x: number() }) }, outputs: { y: number() },
        execute({ inputs: { item }, previous, saveState, rest }) {
            const seen = (previous?.state ?? 0) + (item?.x ?? 0);
            saveState(seen);
            if (item?.x < 1) rest();
            return { y: seen };
        }"),
    ("idle", "everyTick: true, inputs: { x: number() }, outputs: { y: number() },
        execute({ inputs: { x }, rest }) { appendFileSync('log', x + ' '); if (x !== 5) rest(); return { y: x }; }"),
    ("runs", "remembers: true, inputs: { x: number() }, outputs: { y: number() },
        execute: ({ previous }) => ({ y: (previous?.outputs.y ?? 0) + 1 })"),
    ("terms", "remembers: true, inputs: { term: variadic(number()) }, outputs: { y: string() },
        execute: ({ inputs: { term }, previous, changed, names }) => ({ y: JSON.stringify([term, previous?.inputs.term, changed('term'), names.term]) })"),
    ("age", "everyTick: true, inputs: { x: number() }, outputs: { y: number() },
        execute: ({ inputs: { x }, tick }) => ({ y: x + 100 * tick })"),
    ("strict", "inputs: { x: number() }, outputs: { y: number() },
        execute({ inputs: { x } }) { if (x < 0) throw Error('below zero: ' + x); return x === null ? null : { y: x }; }"),
    ("log", "inputs: { x: number(), by: input(number(), 1) }, outputs: { y: number() },
        execute({ inputs: { x, by } }) { appendFileSync('log', x + ' '); return { y: x * by }; }"),
    ("tag", "inputs: { x: number() }, outputs: { name: string(), spot: struct({ at: vector(2), odd: boolean() }) },
        execute: ({ inputs: { x } }) => ({ name: x === 1 ? null : 'n' + x, spot: x === 0 ? null : { at: [x, 0], odd: x === 1 } })"),
    ("later", "delay: 'wait', inputs: { x: number(), wait: input(number(), 0.002) }, outputs: { y: number() },
        execute: ({ inputs: { x } }) => ({ y: x })"),
    ("wary", "delay: 'wait', inputs: { x: number(), wait: input(number(), 0.001) }, outputs: { y: number() },
        execute({ inputs: { x } }) { if (x < 0) throw Error('below zero: ' + x); return { y: x }; }"),
    ("bulky", "delay: 'wait', inputs: { x: number(), wait: input(number(), 0.01) }, outputs: { y: string() },
        execute: ({ inputs: { x } }) => ({ y: String(x).repeat(3e7) })"),
    ("say", "inputs: { x: string() }, outputs: { y: string() }, execute: ({ inputs: { x } }) => ({ y: x })"),
    ("first", "inputs: { x: string() }, outputs: { y: string() }, execute: ({ inputs: { x } }) => ({ y: x?.[0] ?? null })"),
    ("keep", "remembers: true, everyTick: true, inputs: { x: any() }, outputs: { y: string() },
        execute({ inputs: { x }, previous, saveState }) {
            const past = [...(previous?.state ?? []), x], seen = globalThis.seen ??= [];
            past.slice(0, -1).forEach((item, i) => { if (seen[i] !== undefined && item !== seen[i]) throw Error('copied ' + i); seen[i] = item; });
            saveState(past);
            const last = past.at(-1), mine = previous?.state.at(-1);
            if (mine && !(Object.isFrozen(mine) && mine.every(row => typeof row !== 'object' || Object.isFrozen(row)))) throw Error('open');
            return { y: JSON.stringify(past.map(list => list.length)) + last.length };
        }"),
    ("set", "config: { to: [] }, outputs: { out: array(number()) }, execute: ({ config: { to } }) => ({ out: to })"),
    ("slow", "inputs: { x: number() }, outputs: { y: number() }, async execute({ inputs: { x } }) {
            await Bun.sleep(1);
            appendFileSync('log', x + ' ');
            if (x < 0) throw Error('below zero');
            return { y: x * 2 };
        }"),
    ("send", "inputs: { x: number() }, outputs: {},
        connect: () => ({ inputs: { x } }) => appendFileSync('log', x + ' ')"),
    ("gate", "inputs: { x: any(), open: input(boolean(), true) }, outputs: ({ shapes }) => ({ y: shapes.x }),
        execute: ({ inputs: { x, open } }) => ({ y: open ? x : null })"),
    ("gaps", "inputs: { list: array(union(number(), literal(null))) }, outputs: { list: array(union(number(), literal(null))) },
        execute: ({ inputs: { list } }) => ({ list: list?.map(x => x ?? 0).toSpliced(1, 0, null) ?? null })"),
    ("face", "inputs: { x: number() }, outputs: { y: number() }, execute: ({ inputs: { x } }) => ({ y: x * 2 }),
        display: ({ ports, outputs, allOutputs, item }) => [ui.field(gp.text(ports.x.value + ' to ' + outputs.y +
            ', ' + (item + 1) + ' of ' + ports.x.all.map((x, i) => x + '-' + allOutputs.y[i]).join(' ')))]"),
    ("flip", "inputs: { v: vector(3) }, outputs: { v: vector(3) },
        execute: ({ inputs: { v } }) => v === null ? null : { v: v.toReversed() }"),
    ("before", "remembers: true, everyTick: true, inputs: { x: any() }, outputs: ({ shapes }) => ({ y: shapes.x }),
        execute: ({ previous }) => ({ y: previous?.inputs.x ?? null })"),
    ("recall", "remembers: true, everyTick: true, inputs: { x: number() }, outputs: { y: string() },
        execute({ inputs: { x }, previous, changed, tick, saveState, rest }) {
            if (tick === 2 && x < 0) throw Error('below zero');
            const { state, inputs, outputs } = previous ?? {}, runs = (state?.runs ?? 0) + 1;
            saveState(x === 1 ? null : { runs, last: x === 0 ? null : 'at ' + x });
            if (runs > 3) rest();
            return { y: JSON.stringify([runs, state?.last ?? null, inputs?.x ?? null, outputs?.y.length ?? 0, changed('x')]) };
        }"),
    ("same", "inputs: { a: one(), b: one() }, outputs: { y: boolean() }, execute: ({ inputs: { a, b } }) => ({ y: equalValues(a, b) })"),
    ("loose", "inputs: { x: any() }, outputs: { y: any() }, execute: ({ inputs: { x } }) => ({ y: x })"),
    ("spoil", "inputs: { list: any() }, outputs: { y: number() }, execute({ inputs: { list } }) { list[0] = 9; return { y: 1 }; }"),
    ("break", "inputs: { list: any() }, outputs: { y: number() }, execute({ inputs: { list } }) { list[2].more.tags[1] = 'x'; return { y: 1 }; }"),
    ("cells", "inputs: { rows: any() }, outputs: { name: array(string()), n: array(number()) },
        execute: ({ inputs, column }) => Object.fromEntries(['name', 'n'].map(key => [key, column('rows', key) ?? withGaps(inputs.rows.map(row => row[key]))]))"),
    ("many", "inputs: { list: array(any()) }, outputs: ({ shapes }) => ({ list: shapes.list }), execute: ({ inputs: { list } }) => ({ list })"),
    ("nest", "inputs: { list: array(array(number())) }, outputs: { list: array(array(number())) }, execute: ({ inputs: { list } }) => ({ list })"),
    ("spots", "inputs: { list: array(vector(2)) }, outputs: { list: array(vector(2)) }, execute: ({ inputs: { list } }) => ({ list })"),
    ("trim", "inputs: { list: array(struct({ id: number(), at: union(vector(2), literal(null)) })) }, outputs: { list: any() }, execute: ({ inputs: { list } }) => ({ list })"),
    ("away", "inputs: { list: array(any()) }, outputs: { list: array(any()) }, async execute({ inputs: { list } }) { return { list: [...list] }; }"),
    ("pass", "inputs: { x: any() }, outputs: ({ shapes }) => ({ y: shapes.x }), execute: ({ forward }) => ({ y: forward('x') })"),
    ("kind", "inputs: { x: number() }, outputs: { y: struct({ kind: union(literal('dot'), literal('line')), x: number() }) },
        execute: ({ inputs: { x } }) => ({ y: x === 0 ? null : { kind: x < 0 ? 'box' : 'dot', x } })"),
    ("peek", "inputs: { x: struct({ id: number(), at: union(vector(2), literal(null)) }) }, outputs: { y: string() },
        execute: ({ inputs: { x } }) => ({ y: JSON.stringify(x) })"),
    ("fussy", "remembers: true, everyTick: true, inputs: { x: struct({ at: vector(2), id: number() }) }, outputs: { y: any() },
        execute: ({ inputs: { x }, previous }) => ({ y: [x, previous?.inputs.x ?? null] })"),
    ("wrap", "remembers: true, everyTick: true, inputs: { x: number() },
        outputs: { y: struct({ at: union(vector(2), literal(null)), more: optional(struct({ tags: array(string()) })) }), any: any() },
        execute({ inputs: { x }, previous }) {
            const tags = [...previous?.outputs.y?.more?.tags ?? [], 't' + x];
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
    ("tint", "color(3)"),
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
        let source =
            format!("import {{ appendFileSync }} from 'node:fs'; export default {{ {body} }}");
        engine.register_at(kind, &source, None).unwrap();
    };
    for (kind, body) in NODES {
        add(kind, body);
    }
    for (kind, shape) in TYPES {
        add(
            kind,
            &format!(
                "everyTick: true, config: {{ ticks: [] }}, outputs: {{ out: {shape} }},
                execute: ({{ config: {{ ticks }}, tick }}) => ({{ out: ticks[Math.min(tick, ticks.length - 1)] }})"
            ),
        );
    }
    engine
}

fn plan(nodes: Value, wires: &[&str]) -> Graph {
    let nodes: Vec<Value> = nodes
        .as_object()
        .unwrap()
        .iter()
        .map(|(id, node)| match node {
            Value::String(kind) => json!({"id": id, "kind": kind}),
            Value::Array(parts) if TYPES.iter().any(|(kind, _)| parts[0] == *kind) => {
                json!({"id": id, "kind": parts[0], "config": {"ticks": parts[1..]}})
            }
            Value::Array(parts) => json!({"id": id, "kind": parts[0], "config": parts[1]}),
            _ => panic!("{node}"),
        })
        .collect();
    let end = |text: &str| {
        let (node, port) = text.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let connections: Vec<Value> = wires
        .iter()
        .map(|wire| {
            let (from, to) = wire.split_once(" > ").unwrap();
            json!({"from": end(from), "to": end(to)})
        })
        .collect();
    serde_json::from_value(
        json!({"simulation_hz": 1000, "nodes": nodes, "connections": connections}),
    )
    .unwrap()
}

impl Lab {
    fn new(nodes: Value, wires: &[&str]) -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let live = engine(&folder).live(&plan(nodes, wires)).unwrap();
        Self {
            folder,
            live,
            next: 0,
        }
    }

    fn step(&mut self) -> &mut Self {
        let time = Duration::from_millis(self.next);
        self.live.advance_to(time, 1).unwrap();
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
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2, 3]], "one": ["number", 10], "double": "double", "add": "add", "sum": "sum"}),
        &[
            "in.out > double.x",
            "double.y > add.a",
            "one.out > add.b",
            "add.y > sum.list",
        ],
    );
    lab.step();
    assert_eq!(lab.see("double", "y"), json!([2, 4, 6]));
    assert_eq!(lab.see("add", "y"), json!([12, 14, 16]));
    assert_eq!(lab.see("sum", "y"), json!(42));
    assert_eq!(
        lab.shape("add", "y"),
        json!({"items": "number", "length": "*"})
    );
    assert_eq!(lab.shape("sum", "y"), json!("number"));
}

#[test]
fn a_single_thing_at_a_port_for_a_list_is_a_list_of_one() {
    let mut lab = Lab::new(
        json!({
            "one": ["number", 4, null, 5], "word": ["word", "abc"], "three": ["three", [1, 2, 3]],
            "row": ["numbers", [1, 2]], "grid": ["grid", [[1, 2], [3]]], "points": ["points", [[1, 2, 3]]],
            "any": ["rows", 4, [1, 2], null, "x"], "mixed": ["mixed", 6, [1, 2], null],
            "sum": "sum", "parts": "sum", "rows": "sum", "loose": "sum", "either": "sum",
            "text": "many", "vector": "many", "list": "many", "lists": "many", "vectors": "many",
            "nest": "nest", "nests": "nest", "unknown": "many",
        }),
        &[
            "one.out > sum.list",
            "three.out > parts.list",
            "grid.out > rows.list",
            "any.out > loose.list",
            "mixed.out > either.list",
            "word.out > text.list",
            "three.out > vector.list",
            "row.out > list.list",
            "grid.out > lists.list",
            "points.out > vectors.list",
            "row.out > nest.list",
            "grid.out > nests.list",
            "any.out > unknown.list",
        ],
    );
    let vector = json!({"items": "number", "length": 3, "vector": true});
    let alone = json!({"items": vector, "length": 1});
    assert_eq!(lab.shape("vector", "list"), alone);
    assert_eq!(
        lab.shape("text", "list"),
        json!({"items": "string", "length": 1})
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
    let mut lab = Lab::new(
        json!({"a": ["numbers", [1, 2], [1, 2, 3], [1]], "b": ["numbers", [5, 6]], "add": "add"}),
        &["a.out > add.a", "b.out > add.b"],
    );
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
    let mut lab = Lab::new(
        json!({
            "three": ["three", [2, 3, 6]], "points": ["points", [[2, 3, 6], [0, 3, 4]]],
            "numbers": ["numbers", [1, 2, 3]], "grid": ["grid", [[1, 2], [], [3]]],
            "norm": "norm", "norms": "norm", "whole": "either", "each": "either",
            "double": "double", "sums": "sum", "add": "add", "row": ["numbers", [10, 20, 30]],
            "moved": "add", "scaled": "add",
        }),
        &[
            "three.out > norm.v",
            "points.out > norms.v",
            "three.out > whole.v",
            "numbers.out > each.v",
            "grid.out > double.x",
            "grid.out > sums.list",
            "grid.out > add.a",
            "row.out > add.b",
            "points.out > moved.a",
            "three.out > moved.b",
            "three.out > scaled.a",
            "row.out > scaled.b",
        ],
    );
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
        json!({"items": {"items": "number", "length": "*"}, "length": "*"})
    );
    assert_eq!(lab.see("add", "y"), json!([[11, 12], [], [33]]));
    assert_eq!(lab.see("moved", "y"), json!([[4, 6, 12], [2, 6, 10]]));
    let vector = json!({"items": "number", "length": 3, "vector": true});
    assert_eq!(
        lab.shape("moved", "y"),
        json!({"items": vector, "length": "*"})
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
    let mut lab = Lab::new(
        json!({
            "three": ["three", [1, 2, 3]], "points": ["points", [[1, 2, 3], [4, 5, 6]]], "many": ["points", many],
            "any": ["rows", [1, 2, 3]], "color": ["tint", [1, 0, 0]],
            "one": "place", "each": "place", "long": "place", "loose": "place", "sole": "spots", "list": "spots",
        }),
        &[
            "three.out > one.at",
            "points.out > each.at",
            "many.out > long.at",
            "any.out > loose.at",
            "three.out > sole.list",
            "points.out > list.list",
        ],
    );
    lab.step();
    assert_eq!(lab.see("one", "at"), json!([1, 2]));
    assert_eq!(lab.see("each", "at"), json!([[1, 2], [4, 5]]));
    assert_eq!(lab.see("long", "at"), json!(flat));
    assert_eq!(lab.see("loose", "at"), json!([1, 2]));
    assert_eq!(lab.see("sole", "list"), json!([[1, 2]]));
    assert_eq!(lab.see("list", "list"), json!([[1, 2], [4, 5]]));
    let two: Shape =
        serde_json::from_value(json!({"items": "number", "length": 2, "vector": true})).unwrap();
    assert!(two.takes(&lab.live.interfaces()["three"].outputs["out"]));
    assert!(!two.accepts(&lab.live.interfaces()["color"].outputs["out"]));
}

#[test]
fn a_yes_or_no_counts_as_a_number_and_a_number_is_written_as_text() {
    let mut lab = Lab::new(
        json!({
            "on": ["flags", [true, false]], "size": ["number", 37.7749295, null], "sizes": ["numbers", [1, 0.25]],
            "yes": ["rows", true], "half": ["rows", 0.1 + 0.2],
            "part": "gate", "count": "double", "rest": "double", "bit": "double", "kind": "either",
            "word": "say", "words": "say", "loose": "say",
        }),
        &[
            "on.out > count.x",
            "on.out > part.x",
            "on.out > part.open",
            "part.y > rest.x",
            "yes.out > bit.x",
            "yes.out > kind.v",
            "size.out > word.x",
            "sizes.out > words.x",
            "half.out > loose.x",
        ],
    );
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
        let paint = lab.live.prepare_preview(&[], Some(&wire), false, None);
        let frame = paint(&mut Presenter::default()).unwrap();
        assert_eq!(frame.sample.as_deref(), Some(tip));
    }
    assert_eq!(lab.see("count", "y"), json!([2, 0]));
    assert_eq!(lab.see("rest", "y"), json!([2, null]));
    assert_eq!(lab.see("bit", "y"), 2);
    assert_eq!(lab.see("kind", "y"), "number");
    assert_eq!(lab.see("words", "y"), json!(["1", "0.25"]));
    assert_eq!(lab.see("loose", "y"), "0.3");
    assert_eq!(lab.step().see("word", "y"), Value::Null);
    let shape = |kind| serde_json::from_value::<Shape>(kind).unwrap();
    let [flag, number, text] = ["boolean", "number", "string"].map(|kind| shape(json!(kind)));
    let either = shape(json!({"union": ["string", "number"]}));
    assert!(number.rewrites(&flag) && text.rewrites(&number) && !either.rewrites(&number));
    assert!(!text.takes(&flag) && !number.takes(&text) && !flag.takes(&number));
}

#[test]
fn a_port_for_anything_goes_along_when_another_port_runs_the_node_per_item() {
    let mut lab = Lab::new(
        json!({
            "words": ["words", ["a", "b"]], "three": ["three", [1, 2, 3]], "on": ["flags", [true, false]],
            "whole": "gate", "each": "gate", "shared": "gate",
        }),
        &[
            "words.out > whole.x",
            "words.out > each.x",
            "on.out > each.open",
            "three.out > shared.x",
            "on.out > shared.open",
        ],
    );
    lab.step();
    assert_eq!(lab.see("whole", "y"), json!(["a", "b"]));
    assert_eq!(lab.see("each", "y"), json!(["a", null]));
    assert_eq!(lab.see("shared", "y"), json!([[1, 2, 3], null]));
}

#[test]
fn a_port_for_one_of_any_type_takes_the_items_of_a_list() {
    let mut lab = Lab::new(
        json!({
            "words": ["words", ["a", "b"]], "points": ["points", [[1, 2, 3], [3, 2, 1]]], "three": ["three", [1, 2, 3]],
            "grid": ["grid", [[1, 2], [3]]], "x": ["number", 1], "loose": "loose",
            "empty": "same", "point": "same", "cell": "same", "unknown": "same",
        }),
        &[
            "words.out > empty.a",
            "points.out > point.a",
            "three.out > point.b",
            "grid.out > cell.a",
            "x.out > cell.b",
            "words.out > loose.x",
            "loose.y > unknown.a",
            "words.out > unknown.b",
        ],
    );
    lab.step();
    assert_eq!(lab.see("empty", "y"), json!([false, false]));
    assert_eq!(lab.see("point", "y"), json!([true, false]));
    assert_eq!(lab.see("cell", "y"), json!([[true, false], [false]]));
    assert_eq!(lab.see("unknown", "y"), json!([false, false]));
}

#[test]
fn three_numbers_are_one_value_as_a_vector_and_three_items_as_a_list() {
    let mut lab = Lab::new(
        json!({
            "three": ["three", [1, 2, 3]], "trio": ["trio", [1, 2, 3]], "on": ["flags", [true, false, true]],
            "part": "double", "each": "double", "vector": "gate", "list": "gate",
        }),
        &[
            "three.out > part.x",
            "trio.out > each.x",
            "part.y > vector.x",
            "each.y > list.x",
            "on.out > vector.open",
            "on.out > list.open",
        ],
    );
    lab.step();
    assert_eq!(lab.see("list", "y"), json!([2, null, 6]));
    let whole = json!([2, 4, 6]);
    assert_eq!(lab.see("vector", "y"), json!([whole, null, whole]));
}

#[test]
fn an_empty_list_gives_an_empty_list_and_no_list_gives_nothing() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [], null, [4]], "double": "double", "sum": "sum"}),
        &["in.out > double.x", "double.y > sum.list"],
    );
    assert_eq!(
        lab.ticks(3, "double", "y"),
        [json!([]), Value::Null, json!([8])]
    );
}

#[test]
fn memory_belongs_to_a_position_or_to_an_id() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2], [1, 2, 3], null, [1], [1, 1]], "total": "total"}),
        &["in.out > total.x"],
    );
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
    let mut lab = Lab::new(
        json!({"in": ["records", [a, b], [c, b, a], [a], [a, b], [a, a]], "tally": "tally"}),
        &["in.out > tally.item"],
    );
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
    let nodes =
        json!({"in": ["numbers", [1, 2]], "one": ["number", 5], "total": "total", "add": "add"});
    let mut lab = Lab::new(nodes.clone(), &["in.out > total.x", "total.y > add.a"]);
    lab.step().step();
    let mut next = nodes.clone();
    next["add"] = json!(["add", {"b": 7}]);
    lab.live
        .update(&plan(next, &["in.out > total.x", "total.y > add.a"]))
        .unwrap();
    assert_eq!(lab.step().see("add", "y"), json!([10, 13]));
    lab.live
        .update(&plan(nodes, &["one.out > total.x", "total.y > add.a"]))
        .unwrap();
    assert_eq!(lab.step().see("total", "y"), json!(5));
}

#[test]
fn a_node_reacts_when_one_of_its_lists_goes_and_comes_back() {
    let mut lab = Lab::new(
        json!({
            "stays": ["numbers", [1, 2]], "goes": ["numbers", [3, 4], null, [3, 5]], "add": "add",
        }),
        &["stays.out > add.a", "goes.out > add.b"],
    );
    assert_eq!(
        lab.ticks(3, "add", "y"),
        [json!([4, 6]), json!([null, null]), json!([4, 7])]
    );
}

#[test]
fn a_node_at_rest_runs_again_only_for_what_changed() {
    let mut lab = Lab::new(
        json!({"in": ["number", 1, 1, 5, 5, 5, 2, 2], "idle": "idle"}),
        &["in.out > idle.x"],
    );
    lab.ticks(7, "idle", "y");
    assert_eq!(lab.log(), "1 5 5 5 2 ");
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2], [1, 2], [1, 5], [1, 5], [3, 1], null, null], "idle": "idle"}),
        &["in.out > idle.x"],
    );
    let seen = lab.ticks(7, "idle", "y");
    assert_eq!(seen[3..5], [json!([1, 5]), json!([3, 1])]);
    assert_eq!(seen[6], json!(null));
    assert_eq!(lab.log(), "1 2 5 5 3 1 ");
}

#[test]
fn a_node_that_only_remembers_runs_when_its_input_changes() {
    let mut lab = Lab::new(
        json!({"in": ["number", 1, 1, 5, 5], "runs": "runs"}),
        &["in.out > runs.x"],
    );
    assert_eq!(lab.ticks(4, "runs", "y"), [1, 1, 2, 2]);
}

#[test]
fn the_inputs_of_a_group_arrive_as_a_list() {
    let mut lab = Lab::new(
        json!({
            "one": ["number", 1, 5], "two": ["number", 2], "many": ["numbers", [3, 4]],
            "whole": "terms", "items": "terms",
        }),
        &[
            "one.out > whole.term0",
            "two.out > whole.term2",
            "many.out > items.term0",
            "two.out > items.term2",
        ],
    );
    let first = r#"[[1,2],null,false,["term0","term2"]]"#;
    let next = r#"[[5,2],[1,2],true,["term0","term2"]]"#;
    assert_eq!(lab.ticks(3, "whole", "y"), [first, next, next]);
    let items = [3, 4].map(|n| format!(r#"[[{n},2],null,false,["term0","term2"]]"#));
    assert_eq!(lab.see("items", "y"), json!(items));
}

#[test]
fn a_node_with_memory_goes_on_when_its_list_goes() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [3, 4], null], "later": "later"}),
        &["in.out > later.x"],
    );
    let none = json!([null, null]);
    assert_eq!(
        lab.ticks(4, "later", "y"),
        [none.clone(), none.clone(), json!([3, 4]), none.clone()]
    );
    let gone = json!({"in": ["numbers", null], "later": "later"});
    lab.live.update(&plan(gone, &["in.out > later.x"])).unwrap();
    assert_eq!(lab.step().see("later", "y"), none);
    lab.live.reset().unwrap();
    lab.next = 0;
    assert_eq!(lab.step().see("later", "y"), Value::Null);
}

#[test]
fn an_item_that_fails_leaves_a_hole_and_the_others_go_on() {
    let mut lab = Lab::new(
        json!({
            "in": ["numbers", [1, -2, 3, -4], [1, 2, 3, -4], [1, 2, 3, 4]], "strict": "strict",
            "double": "double", "sum": "sum", "length": "length", "pass": "pass",
        }),
        &[
            "in.out > strict.x",
            "strict.y > double.x",
            "strict.y > sum.list",
            "strict.y > pass.x",
            "pass.y > length.list",
        ],
    );
    lab.step();
    assert_eq!(lab.see("double", "y"), json!([2, null, 6, null]));
    assert_eq!(lab.see("sum", "y"), Value::Null);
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
    let mut lab = Lab::new(
        json!({
            "in": ["numbers", [1, -2, 3]], "strict": "strict", "plus": "plus", "gaps": "gaps",
            "after": "plus", "sum": "sum", "nothing": ["numbers", null], "none": "plus",
        }),
        &[
            "in.out > strict.x",
            "strict.y > plus.a",
            "strict.y > gaps.list",
            "gaps.list > after.a",
            "gaps.list > sum.list",
            "nothing.out > none.a",
        ],
    );
    lab.step();
    assert_eq!(lab.see("plus", "y"), json!([1, 0, 3]));
    assert_eq!(lab.see("gaps", "list"), json!([1, null, 0, 3]));
    assert_eq!(lab.see("after", "y"), json!([1, 0, 0, 3]));
    assert_eq!(lab.see("sum", "y"), Value::Null);
    let error = lab.error("sum").unwrap();
    assert_eq!(error, "Item 1 of List is empty.");
    assert_eq!(lab.error("gaps"), None);
    assert_eq!(lab.see("none", "y"), Value::Null);
}

#[test]
fn only_the_items_that_changed_run_again() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2, 3], [1, 5, 3], [1, 5, 3, 4], [1, 5]], "by": ["number", 1, 1, 1, 1, 2], "log": "log"}),
        &["in.out > log.x", "by.out > log.by"],
    );
    lab.ticks(5, "log", "y");
    assert_eq!(lab.log(), "1 2 3 5 4 1 5 ");
    assert_eq!(lab.see("log", "y"), json!([2, 10]));
}

#[test]
fn every_item_waits_its_own_delay() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2], [3, 2], [3, 9]], "wait": ["numbers", [0.001, 0.003]], "later": "later"}),
        &["in.out > later.x", "wait.out > later.wait"],
    );
    assert_eq!(
        lab.ticks(6, "later", "y"),
        [
            json!([null, null]),
            json!([1, null]),
            json!([3, null]),
            json!([3, 2]),
            json!([3, 2]),
            json!([3, 9])
        ]
    );
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 10], [2, 20]], "wait": ["numbers", [0.004, 0.001], [0.001, 0]], "later": "later"}),
        &["in.out > later.x", "wait.out > later.wait"],
    );
    let last = json!([2, 20]);
    assert_eq!(
        lab.ticks(6, "later", "y"),
        [
            json!([null, null]),
            json!([null, 20]),
            last.clone(),
            last.clone(),
            last.clone(),
            last
        ]
    );
}

#[test]
fn a_node_with_a_delay_that_fails_goes_on_with_what_is_under_way() {
    for list in [false, true] {
        let of = |n: Value| if list { json!([n]) } else { n };
        let shape = |kind: &str| {
            if list {
                format!("{kind}s")
            } else {
                kind.to_owned()
            }
        };
        let mut lab = Lab::new(
            json!({"in": [shape("number"), of(json!(1)), of(json!(-1)), of(json!(-1)), of(json!(3))], "wary": "wary"}),
            &["in.out > wary.x"],
        );
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push((lab.step().see("wary", "y"), lab.error("wary").is_some()));
        }
        let expected = [
            (Value::Null, false),
            (json!(1), true),
            (json!(1), true),
            (json!(1), false),
            (json!(3), false),
        ];
        assert_eq!(seen, expected.map(|(value, failed)| (of(value), failed)));
    }
}

#[test]
fn a_delay_without_room_says_so_and_still_ends_on_the_last_value() {
    for list in [false, true] {
        let of = |n: Value| if list { json!([n]) } else { n };
        let kind = if list { "numbers" } else { "number" };
        let mut lab = Lab::new(
            json!({"in": [kind, of(json!(1)), of(json!(2)), of(json!(3)), of(json!(4))], "bulky": "bulky", "first": "first"}),
            &["in.out > bulky.x", "bulky.y > first.x"],
        );
        let mut seen = vec![];
        for tick in 0..520 {
            lab.step();
            if [2, 3, 12, 519].contains(&tick) {
                seen.push((lab.see("first", "y"), lab.error("bulky").is_some()));
            }
        }
        let expected = [
            (Value::Null, false),
            (Value::Null, true),
            (json!("3"), true),
            (json!("4"), false),
        ];
        assert_eq!(seen, expected.map(|(value, failed)| (of(value), failed)));
    }
}

#[test]
fn a_saved_state_is_copied_once_and_can_not_be_changed() {
    for (kind, list) in [
        ("numbers", json!([1, 2])),
        ("points", json!([[1, 2, 3]])),
        ("numbers", json!(vec![7; 100])),
    ] {
        let mut lab = Lab::new(
            json!({"in": [kind, list], "keep": "keep"}),
            &["in.out > keep.x"],
        );
        let seen = lab.ticks(4, "keep", "y");
        assert_eq!(lab.error("keep"), None);
        let n = list.as_array().unwrap().len();
        assert_eq!(seen[3], format!("[{n},{n},{n},{n}]{n}"));
    }
}

#[test]
fn a_loop_keeps_every_item_apart() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 10]], "plus": "plus", "back": ["later", {"wait": 0.001}]}),
        &["in.out > plus.b", "plus.y > back.x", "back.y > plus.a"],
    );
    let shape = json!({"items": "number", "length": "*"});
    assert_eq!(lab.shape("plus", "y"), shape);
    assert_eq!(lab.shape("back", "y"), shape);
    assert_eq!(
        lab.ticks(3, "plus", "y"),
        [json!([1, 10]), json!([2, 20]), json!([3, 30])]
    );
}

#[test]
fn a_background_node_works_through_the_items_that_changed() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2, 3], [1, 7, 3]], "slow": "slow", "double": "double"}),
        &["in.out > slow.x", "slow.y > double.x"],
    );
    until(|| {
        lab.live.settle(Duration::from_millis(50)).unwrap();
        lab.step().see("double", "y") == json!([4, 28, 12])
    });
    assert_eq!(lab.log(), "1 2 3 7 ");
}

#[test]
fn a_background_node_works_through_its_items_during_a_pause() {
    let nodes = |to: Value| json!({"in": ["set", {"to": to}], "slow": "slow", "double": "double"});
    let wires = ["in.out > slow.x", "slow.y > double.x"];
    let mut lab = Lab::new(nodes(json!([1, 2, 3])), &wires);
    lab.step();
    for (to, seen) in [
        (json!([1, 2, 3]), json!([4, 8, 12])),
        (json!([1, 7, 3]), json!([4, 28, 12])),
    ] {
        lab.live.update(&plan(nodes(to), &wires)).unwrap();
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
fn a_connected_node_receives_every_item_that_changed() {
    let mut lab = Lab::new(
        json!({"in": ["numbers", [1, 2, 3], [1, 7, 3]], "send": "send"}),
        &["in.out > send.x"],
    );
    lab.step().step();
    until(|| {
        lab.live.settle(Duration::from_millis(5)).unwrap();
        lab.refresh();
        lab.log() == "1 2 3 7 "
    });
}

#[test]
fn a_card_shows_one_item_and_can_read_them_all() {
    let mut lab = Lab::new(
        json!({
            "in": ["numbers", [1, 2, 3]], "face": "face", "alone": ["face", {}],
            "none": ["numbers", null], "bare": "face",
            "rows": ["grid", [[1, 2], [3, 4, 5]]], "deep": "face",
            "more": ["numbers", (1..=100).collect::<Vec<_>>()], "wide": "face", "sum": "sum",
        }),
        &[
            "more.out > wide.x",
            "in.out > face.x",
            "none.out > bare.x",
            "in.out > sum.list",
            "rows.out > deep.x",
        ],
    );
    lab.step();
    let mut presenter = Presenter::default();
    let mut card = |picks: &[usize], id: &str| {
        lab.live.pick(picks.to_vec());
        let show = lab.live.prepare_preview(&[id.into()], None, false, None);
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
        assert!(card["widgets"].to_string().contains(text), "{card}");
    }
    assert_eq!(card(&[0], "in")["counts"], json!([{}, {"out": 3}]));
    assert_eq!(card(&[0], "sum")["counts"], json!([{"list": 3}, {}]));
}

#[test]
fn a_card_starts_empty_when_its_one_value_becomes_a_list_or_the_other_way_round() {
    let feeds = [
        json!(["number", 7]),
        json!(["numbers", [1, 2]]),
        json!(["grid", [[1, 2], [3]]]),
    ];
    let wires = ["in.out > face.x"];
    let mut lab = Lab::new(json!({"in": feeds[0], "face": "face"}), &wires);
    let mut from = 0;
    for to in [0, 1, 1, 2, 2, 0, 2, 1, 0] {
        lab.step().refresh();
        let next = plan(json!({"in": feeds[to], "face": "face"}), &wires);
        lab.live.update(&next).unwrap();
        let show = lab.live.prepare_preview(&["face".into()], None, true, None);
        let frame = show(&mut Presenter::default()).unwrap();
        let card = frame.displays["face"].to_string();
        assert_eq!(card.contains("null to null"), from != to, "{card}");
        from = to;
    }
}

#[test]
fn a_list_of_the_wrong_items_is_refused_by_what_the_items_are() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let graph = plan(
        json!({"in": ["words", ["a"]], "double": "double"}),
        &["in.out > double.x"],
    );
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
        let mut lab = Lab::new(
            json!({
                "parts": ["numbers", parts(0), parts(1), parts(2), parts(3)], "some": "tag", "twice": "double",
                "named": ["records", named(0), named(1), named(2), named(3)], "tally": "tally",
                "rows": ["rows", rows(0), rows(1), rows(1)], "cells": "cells", "same": "pass",
                "deep": ["deep", deep(0), deep(1), deep(1)], "loose": "loose", "trim": "trim", "away": "away", "break": "break",
                "in": ["numbers", numbers(0), numbers(1), numbers(1)],
                "at": ["points", points(0), points(1), points(1)],
                "runs": "runs", "age": "age", "strict": "strict", "double": "double", "flip": "flip", "norm": "norm", "later": "later",
                "slow": "slow", "before": "before", "back": "before", "pass": "pass", "spoil": "spoil",
                "tag": "tag", "recall": "recall", "kind": "kind", "wrap": "wrap", "peek": "peek", "fussy": "fussy", "late": ["numbers", late(0), late(1), late(2)],
            }),
            &[
                "in.out > runs.x",
                "in.out > age.x",
                "in.out > strict.x",
                "strict.y > double.x",
                "at.out > flip.v",
                "flip.v > norm.v",
                "in.out > later.x",
                "in.out > slow.x",
                "double.y > before.x",
                "at.out > back.x",
                "flip.v > pass.x",
                "at.out > spoil.list",
                "in.out > tag.x",
                "in.out > recall.x",
                "late.out > kind.x",
                "in.out > wrap.x",
                "rows.out > cells.rows",
                "rows.out > same.x",
                "parts.out > some.x",
                "parts.out > twice.x",
                "named.out > tally.item",
                "deep.out > loose.x",
                "loose.y > trim.list",
                "loose.y > away.list",
                "deep.out > break.list",
                "away.list > peek.x",
                "away.list > fussy.x",
            ],
        );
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
            let said = ["readonly", "must not change a list"][usize::from(count > 64)];
            let error = lab.error(node).unwrap();
            assert!(error.contains(said), "{error}");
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
