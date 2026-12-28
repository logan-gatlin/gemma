use crate::common::{graph, library_node};
use gemma::{Engine, LiveGraph, Values};
use serde_json::{Value, json};

fn engine(kinds: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for (kind, body) in kinds {
        let source = format!("export default {{ {body} }}");
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
}

fn ran(engine: &mut Engine, nodes: Value, id: &str) -> Values {
    let ran = engine.compile(&graph(nodes)).unwrap().run();
    ran.unwrap()[id].clone()
}

fn seen(live: &mut LiveGraph, id: &str) -> Value {
    live.refresh(&[id.to_owned()]).unwrap();
    assert_eq!(live.errors().get(id), None);
    json!(live.results()[id])
}

const GIVES: (&str, &str) = (
    "gives",
    "settings: { v: setting(any(), 1), of: setting(any(), { type: 'number' }) },
    outputs: ({ of }) => ({ v: of }), execute: ({ v }) => ({ v })",
);
const TOLD: &str =
    "outputs: { told: string() }, execute: given => ({ told: JSON.stringify(given) })";

#[test]
fn a_limit_from_a_setting_holds_a_cable_at_once() {
    let engine = engine(&[
        GIVES,
        (
            "capped",
            "settings: { cap: setting(number(), 1) }, inputs: ({ cap }) => ({ x: input(number({ max: cap }), 0) }),
            outputs: { z: number() }, execute: ({ x }) => ({ z: x })",
        ),
    ]);
    let nodes = |cap: u32| {
        graph(json!({
            "s": {"kind": "gives", "settings": {"v": 9}},
            "n": {"kind": "capped", "settings": {"cap": cap}, "inputs": {"x": "s.v"}},
        }))
    };
    let mut live = engine.live(&nodes(1)).unwrap();
    for (cap, z) in [(1, 1), (2, 2), (10, 9), (3, 3)] {
        live.update(&nodes(cap)).unwrap();
        assert_eq!(seen(&mut live, "n")["z"], z, "{cap}");
    }
}

#[test]
fn a_saved_value_that_does_not_fit_gives_way_to_the_first_one() {
    let high = "check(n) { if (n > 7) throw 'Too high'; }";
    let body = format!(
        "inputs: () => ({{ x: optional(any()),
            ...typeOf('x')?.type === 'number' && {{ v: input(number(), 4, '', {{ {high} }}) }} }}), {TOLD}"
    );
    let held = format!(
        "settings: {{ limit: setting(number({{ max: 5 }}), 2) }},
        inputs: ({{ limit }}) => ({{ x: input(number({{ max: limit }}), 1), ...limit > 6 && {{ more: input(number(), 4) }} }}), {TOLD}"
    );
    let late = "settings: { v: setting(number(), 4, '', { async check(n) { if (n > 7) throw 'Too high'; } }) },
        inputs: ({ v }) => ({ ...v > 7 && { x: input(number(), 1) } }),
        outputs: { v: number() }, execute: ({ v }) => ({ v })";
    let mut engine = engine(&[GIVES, ("reveals", &body), ("held", &held), ("late", late)]);
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "reveals", "settings": {"v": 11}, "inputs": {"x": "s.v"}},
    });
    assert_eq!(ran(&mut engine, nodes, "n")["told"], r#"{"x":1,"v":4}"#);
    let nodes = json!({"n": {"kind": "held", "settings": {"limit": 7, "x": 10}}});
    assert_eq!(ran(&mut engine, nodes, "n")["told"], r#"{"limit":5,"x":5}"#);

    let nodes = json!({"n": {"kind": "late", "settings": {"v": 11}}});
    assert_eq!(ran(&mut engine, nodes.clone(), "n")["v"], 4);
}

#[test]
fn what_is_not_declared_now_brings_nothing_and_comes_back() {
    let group = format!(
        "settings: {{ yes: setting(boolean(), true) }},
        inputs: ({{ yes }}) => ({{ ...yes && {{ row: i => i < 1 ? number() : optional(number()) }}, z: input(number(), 123) }}), {TOLD}"
    );
    let typed = format!(
        "inputs: () => ({{ v: optional(any()), ...typeOf('v')?.type === 'number' && {{ x: input(number(), 3) }} }}), {TOLD}"
    );
    let mut engine = engine(&[GIVES, ("group", &group), ("typed", &typed)]);
    for (yes, told) in [
        (true, r#"{"yes":true,"z":123,"row":{"row0":1}}"#),
        (false, r#"{"yes":false,"z":123}"#),
    ] {
        let nodes = json!({
            "s": {"kind": "gives"},
            "n": {"kind": "group", "settings": {"yes": yes}, "inputs": {"row0": "s.v"}},
        });
        assert_eq!(ran(&mut engine, nodes, "n")["told"], told);
    }
    let nodes = |given: Value| {
        graph(json!({
            "s": {"kind": "gives", "settings": given},
            "n": {"kind": "typed", "settings": {"x": 12}, "inputs": {"v": "s.v"}},
        }))
    };
    let words = json!({"v": "a", "of": {"type": "string"}});
    let mut live = engine.live(&nodes(json!({}))).unwrap();
    for (given, told) in [
        (json!({}), r#"{"v":1,"x":12}"#),
        (words, r#"{"v":"a"}"#),
        (json!({}), r#"{"v":1,"x":12}"#),
    ] {
        live.update(&nodes(given)).unwrap();
        assert_eq!(seen(&mut live, "n")["told"], told);
    }
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "typed", "settings": {"nowhere": 3}, "inputs": {"gone": "s.v", "v": "s.nowGone"}},
    });
    live.update(&graph(nodes)).unwrap();
    assert_eq!(seen(&mut live, "n")["told"], r#"{"v":null}"#);
    assert_eq!(live.interfaces()["s"].name(false, "nowGone"), "Now gone");
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "group", "settings": {"row": 3}, "inputs": {"yes": "s.v", "row": "s.v", "row0": "s.v"}},
    });
    live.update(&graph(nodes)).unwrap();
    assert_eq!(
        seen(&mut live, "n")["told"],
        r#"{"yes":true,"z":123,"row":{"row0":1}}"#
    );
}

#[test]
fn every_function_of_a_node_sees_the_same_types_and_rows() {
    let mut engine = engine(&[
        GIVES,
        (
            "follows",
            "name: () => typeOf('v')?.type ?? 'ready',
            inputs: { v: optional(any()), row: () => optional(typeOf('v') ?? number()) }",
        ),
        (
            "checked",
            "inputs: { v: optional(any()), x: input(number(), 1, '', { check(n) { if (n > 4 && typeOf('v')) throw 'Too high'; } }) }",
        ),
        (
            "counts",
            &format!(
                "inputs: () => ({{ row: i => i < 2 ? number() : optional(number()),
                ...Object.keys(typeOf('row') ?? {{}}).length === 2 && {{ x: input(number(), 3) }},
                ...typeOf('row0') && {{ y: input(number(), 4) }} }}), {TOLD}"
            ),
        ),
        (
            "mixed",
            &format!(
                "inputs: {{ row: i => input(i === 0 ? number() : optional(string()), i === 0 ? 42 : 'hello') }}, {TOLD}"
            ),
        ),
    ]);
    let mut spec = |nodes: Value| engine.check(&graph(nodes)).unwrap()["n"].clone();
    let alone = spec(json!({"n": {"kind": "follows", "inputs": {"row0": null}}}));
    assert_eq!(alone.title(""), "ready");
    assert_eq!(json!(alone.inputs["row0"]), json!({"type": "number"}));
    let words = json!({"kind": "gives", "settings": {"v": "a", "of": {"type": "string"}}});
    let fed =
        spec(json!({"s": words, "n": {"kind": "follows", "inputs": {"v": "s.v", "row0": null}}}));
    assert_eq!(fed.title(""), "string");
    assert_eq!(json!(fed.inputs["row0"]), json!({"type": "string"}));
    let alone = spec(json!({"n": {"kind": "checked", "settings": {"x": 9}}}));
    assert_eq!(alone.config["x"], 9);
    let fed = spec(
        json!({"s": words, "n": {"kind": "checked", "settings": {"x": 9}, "inputs": {"v": "s.v"}}}),
    );
    assert_eq!(fed.config["x"], 1);

    let mut told = |inputs: Value, kind: &str| {
        let nodes = json!({"s": {"kind": "gives"}, "n": {"kind": kind, "inputs": inputs}});
        ran(&mut engine, nodes, "n")["told"].clone()
    };
    assert_eq!(
        told(json!({}), "counts"),
        r#"{"x":3,"row":{"row0":null,"row1":null}}"#
    );
    let fed = told(json!({"row0": "s.v"}), "counts");
    assert_eq!(fed, r#"{"x":3,"y":4,"row":{"row0":1,"row1":null}}"#);
    assert_eq!(
        told(json!({"row3": null}), "mixed"),
        r#"{"row":{"row3":42}}"#
    );
}

#[test]
fn a_union_takes_what_one_of_its_types_takes() {
    let kinds = [
        ("two", "vector(2)"),
        ("twos", "array(vector(2))"),
        ("numbers", "array(number())"),
        (
            "near",
            "union(number({ min: 0, max: 1 }), vector(2, { min: 2, max: 8 }))",
        ),
        (
            "parts",
            "union(struct({ a: number({ max: 1 }) }), struct({ b: number({ max: 2 }) }))",
        ),
        (
            "grows",
            "union(struct({ a: number() }), struct({ a: number(), b: number() }))",
        ),
        ("words", "string()"),
        ("tinted", "color()"),
        ("colors", "array(color())"),
        ("four", "vector(4)"),
        ("three", "vector(3)"),
    ];
    let bodies = kinds.map(|(kind, input)| {
        (
            kind,
            format!(
                "inputs: {{ x: {input} }}, outputs: {{ x: any() }}, execute: ({{ x }}) => ({{ x }})"
            ),
        )
    });
    let pairs = (
        "pairs",
        "inputs: { x: union(any(), number()), y: number() }, outputs: { z: any() }, execute: ({ x, y }) => ({ z: [x, y] })",
    );
    let places = (
        "places",
        "inputs: { x: union(number(), points({ position: vector(3), ink: optional(color()) })) },
        outputs: { x: any() }, execute({ x }) {
            const { ink, speed } = typeOf('x').items.fields;
            return { x: [ink.type, speed.type, x.position.length, x.ink.length, x.ink[399], x.speed[99]] };
        }",
    );
    let mut all: Vec<_> = bodies.iter().map(|(kind, body)| (*kind, &**body)).collect();
    all.extend([GIVES, pairs, places]);
    let mut engine = engine(&all);
    let number = json!({"type": "number"});
    let list = |items: &Value| json!({"type": "array", "items": items});
    let vector = |length: u32| json!({"type": "vector", "items": number, "length": length});
    let either = |union: [Value; 2]| json!({"type": "union", "union": union});
    let twos = either([vector(2), vector(3)]);
    let any = json!({"type": "any"});
    let texts = json!({"type": "boolean"});
    for (value, of, kind, x) in [
        (json!([3, 2]), twos.clone(), "two", json!([3, 2])),
        (json!([3, 2, 1]), twos.clone(), "two", json!([3, 2])),
        (json!([[3, 2, 1]]), list(&twos), "twos", json!([[3, 2]])),
        (
            json!([1, 2]),
            either([list(&number), list(&texts)]),
            "numbers",
            json!([1, 2]),
        ),
        (json!([-5, 20]), vector(2), "near", json!([2, 8])),
        (json!({"b": 5}), any.clone(), "parts", json!({"b": 2})),
        (
            json!({"a": 1, "b": 2}),
            any.clone(),
            "grows",
            json!({"a": 1, "b": 2}),
        ),
        (
            json!(1.0000000000000002),
            number.clone(),
            "words",
            json!("1.0000000000000002"),
        ),
        (
            json!([1, 0.5, 0]),
            vector(3),
            "tinted",
            json!([1, 0.5, 0, 1]),
        ),
        (
            json!([1, 0.5, 0]),
            any.clone(),
            "tinted",
            json!([1, 0.5, 0, 1]),
        ),
        (
            json!([[0, 1, 0], null, [1, 0, 0]]),
            list(&vector(3)),
            "colors",
            json!([[0, 1, 0, 1], null, [1, 0, 0, 1]]),
        ),
        (
            json!({"length":100,"position":vec![2;300],"ink":vec![0.5;300],"speed":vec![7;100]}),
            json!({"type":"points","items":{"type":"struct","fields":{"position":vector(3),"ink":vector(3),"speed":number}}}),
            "places",
            json!(["color", "number", 300, 400, 1, 7]),
        ),
        (
            json!([2, -3, 0, 1.4]),
            vector(4),
            "tinted",
            json!([1, 0, 0, 1]),
        ),
    ] {
        let nodes = json!({
            "s": {"kind": "gives", "settings": {"v": value, "of": of}},
            "n": {"kind": kind, "inputs": {"x": "s.v"}},
        });
        assert_eq!(ran(&mut engine, nodes, "n")["x"], x, "{kind}");
    }
    let nodes = json!({
        "a": {"kind": "gives", "settings": {"v": [1, 2], "of": list(&number)}},
        "b": {"kind": "gives", "settings": {"v": [4, 5], "of": list(&number)}},
        "n": {"kind": "pairs", "inputs": {"x": "a.v", "y": "b.v"}},
    });
    assert_eq!(ran(&mut engine, nodes, "n")["z"], json!([[1, 4], [2, 5]]));

    engine
        .register_at("color", &library_node("color"), None)
        .unwrap();
    let nodes = json!({
        "c": {"kind": "color", "settings": {"alpha": true, "opacity": 0.2}},
        "n": {"kind": "four", "inputs": {"x": "c.color"}},
    });
    let color = ran(&mut engine, nodes.clone(), "n")["x"].clone();
    assert_eq!(color[3], 0.2);
    let mut nodes = nodes;
    nodes["n"]["kind"] = json!("three");
    assert_eq!(
        ran(&mut engine, nodes, "n")["x"],
        json!(&color.as_array().unwrap()[..3])
    );
}

#[test]
fn a_record_keeps_extra_fields_and_requires_the_named_ones() {
    let mut engine = engine(&[
        (
            "plain",
            "outputs: { v: struct({ a: number() }) }, execute: () => ({ v: { a: 1, extra: 2 } })",
        ),
        (
            "frozen",
            "outputs: { v: struct({ a: number() }) }, execute: () => ({ v: Object.freeze({ a: 1, extra: 2 }) })",
        ),
        (
            "more",
            "outputs: { v: array(struct({ a: number(), extra: number() })) }, execute: () => ({ v: [{ a: 1, extra: 2 }] })",
        ),
        (
            "less",
            "inputs: { x: array(struct({ a: number() })) }, outputs: { x: any() }, execute: ({ x }) => ({ x: x[0] })",
        ),
        (
            "maybe",
            "outputs: { v: struct({ x: optional(number()) }) }, execute: () => ({ v: {} })",
        ),
        ("needs", "inputs: { x: struct({ x: any() }) }"),
        (
            "saved",
            "settings: { kept: setting(struct({ a: number() }), { a: 0 }) }, outputs: { v: struct({ a: number() }) }, execute: ({ kept }) => ({ v: kept })",
        ),
    ]);
    let kept = json!({"a": 2, "nested": {"ids": [1, null, 3]}});
    let nodes = json!({"n": {"kind": "saved", "settings": {"kept": kept}}});
    assert_eq!(ran(&mut engine, nodes, "n")["v"], kept);
    for kind in ["plain", "frozen"] {
        let given = ran(&mut engine, json!({"n": {"kind": kind}}), "n");
        assert_eq!(given["v"], json!({"a": 1, "extra": 2}), "{kind}");
    }
    let nodes = json!({"s": {"kind": "more"}, "n": {"kind": "less", "inputs": {"x": "s.v"}}});
    assert_eq!(
        ran(&mut engine, nodes, "n")["x"],
        json!({"a": 1, "extra": 2})
    );
    let nodes = json!({"s": {"kind": "maybe"}, "n": {"kind": "needs", "inputs": {"x": "s.v"}}});
    let said = engine.compile(&graph(nodes)).err().unwrap().to_string();
    assert!(said.contains('x'), "{said}");
}

#[test]
fn types_have_the_name_of_their_function_and_groups_a_name_of_their_own() {
    let graphics = concat!(env!("GEMMA_TEST_ROOT"), "/libraries/graphics");
    let mut engine = engine(&[]);
    for (kind, of) in [
        ("color", "color()"),
        ("choice", "choice('red', 'green')"),
        ("address", "address('.csv')"),
        ("number", "number()"),
        ("vector", "vector(2)"),
        ("struct", "struct({ transform: transform(2) }, 'path')"),
        ("transform", "transform(3)"),
        ("path", "path()"),
        ("drawing", "drawing()"),
    ] {
        let source = format!(
            "import {{ drawing }} from '{graphics}/drawing.ts'; import {{ path }} from '{graphics}/knots.ts';
            export default {{ inputs: {{ x: optional({of}) }}, outputs: () => ({{ x: {of}, is: number({{ unit: typeOf('x')?.type ?? 'none' }}) }}), name: () => typeOf('x')?.type ?? 'none' }}"
        );
        engine.register_at(kind, &source, None).unwrap();
        let nodes = json!({"a": {"kind": kind}, "n": {"kind": kind, "inputs": {"x": "a.x"}}});
        let specs = engine.check(&graph(nodes)).unwrap();
        assert_eq!(specs["a"].title(""), "none");
        assert_eq!(specs["n"].title(""), kind);
    }
    let twice = "export default { settings: { row: setting(string(), 'hi') }, inputs: { row: () => input(optional(number()), 1) } }";
    assert!(engine.register_at("twice", twice, None).is_err());
}

#[test]
fn a_result_of_several_kinds_fits_a_cable_before_its_input_has_one() {
    let mut engine = engine(&[
        (
            "either",
            "inputs: { x: input(union(string(), vector(4, { name: 'color' })), [1, 2, 3, 4]) },
            outputs: () => ({ y: typeOf('x') ?? union(string(), vector(4, { name: 'color' })) }), execute: ({ x }) => ({ y: x })",
        ),
        ("word", &format!("inputs: {{ x: string() }}, {TOLD}")),
        ("place", &format!("inputs: {{ x: vector(3) }}, {TOLD}")),
        (
            "some",
            "settings: { v: setting(any(), 3) }, inputs: ({ v }) => ({ x: input(union(number(), array(boolean())), v) }),
            outputs: () => ({ y: typeOf('x') ?? union(number(), array(boolean())) }), execute: ({ x }) => ({ y: x })",
        ),
        ("yes", &format!("inputs: {{ x: boolean() }}, {TOLD}")),
        ("number", &format!("inputs: {{ x: number() }}, {TOLD}")),
        GIVES,
    ]);
    for (v, kind, error) in [
        (json!(3), "yes", "X needs true or false, but a number"),
        (
            json!([true, false]),
            "number",
            "X needs a number, but a list",
        ),
    ] {
        let nodes = json!({
            "s": {"kind": "some", "settings": {"v": v}},
            "n": {"kind": kind, "inputs": {"x": "s.y"}},
        });
        let ran = engine.compile(&graph(nodes)).unwrap().run();
        assert!(ran.unwrap_err().to_string().contains(error));
    }
    let nodes = json!({
        "e": {"kind": "either"},
        "p": {"kind": "place", "inputs": {"x": "e.y"}},
    });
    let told = ran(&mut engine, nodes, "p")["told"].clone();
    assert_eq!(told, r#"{"x":[1,2,3]}"#);

    let mut nodes = json!({
        "s": {"kind": "gives", "settings": {"v": "hi", "of": {"type": "string"}}},
        "e": {"kind": "either"},
        "w": {"kind": "word", "inputs": {"x": "e.y"}},
    });
    let mut live = engine.live(&graph(nodes.clone())).unwrap();
    live.refresh(&["w".to_owned()]).unwrap();
    assert!(live.errors()["w"].starts_with("X needs text"));
    nodes["e"]["inputs"] = json!({"x": "s.v"});
    live.update(&graph(nodes)).unwrap();
    assert_eq!(seen(&mut live, "w")["told"], r#"{"x":"hi"}"#);
}

#[test]
fn what_fits_at_the_end_can_be_connected_in_every_order() {
    let mut engine = engine(&[
        GIVES,
        (
            "row",
            "inputs: { in: () => input(optional(any()), null) },
            outputs: () => ({ all: array(Object.values(typeOf('in') ?? {})[0] ?? number()) })",
        ),
        (
            "first",
            "inputs: { list: array(any()) }, outputs: () => ({ item: typeOf('list')?.items ?? number() })",
        ),
        (
            "twice",
            "inputs: { n: input(number(), 1) }, outputs: { n: number() }",
        ),
        ("shown", &format!("inputs: {{ x: texture() }}, {TOLD}")),
        ("place", &format!("inputs: {{ x: vector(3) }}, {TOLD}")),
    ]);
    let texture = json!({"type": "texture"});
    let vector = json!({"type": "vector", "items": {"type": "number"}, "length": 3});
    let chains = [
        (
            &texture,
            "shown",
            ["row", "first"],
            ["in0", "list", "x"],
            ["v", "all", "item"],
        ),
        (
            &vector,
            "place",
            ["twice", "twice"],
            ["n", "n", "x"],
            ["v", "n", "n"],
        ),
    ];
    for (of, end, [one, two], inputs, outputs) in chains {
        let kinds = [("s", "gives"), ("a", one), ("b", two), ("e", end)];
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let mut nodes: Value = kinds
                .iter()
                .map(|(id, kind)| (*id, json!({"kind": kind})))
                .collect();
            nodes["s"]["settings"] = json!({"of": of});
            for (count, at) in order.into_iter().enumerate() {
                let from = format!("{}.{}", kinds[at].0, outputs[at]);
                nodes[kinds[at + 1].0]["inputs"] = json!({inputs[at]: from});
                let specs = engine.check(&graph(nodes.clone()));
                assert!(specs.is_ok(), "{end} {order:?} {count}: {:?}", specs.err());
            }
            let specs = engine.check(&graph(nodes.clone())).unwrap();
            assert_eq!(&json!(specs["b"].outputs[outputs[2]]), of);
            nodes["s"]["settings"] = json!({"of": {"type": "sound"}});
            assert!(engine.check(&graph(nodes)).is_err());
        }
    }
}

#[test]
fn a_cable_that_could_still_fit_is_let_through() {
    let mut engine = engine(&[
        GIVES,
        (
            "dye",
            "inputs: { hue: input(number(), 0) }, outputs: { v: color() }",
        ),
        (
            "row",
            "inputs: { in: () => input(optional(any()), null) }, outputs() {
                const kinds = Object.values(typeOf('in') ?? {});
                return { one: kinds.length > 1 ? union(...kinds) : any(), all: array(number(), kinds.length) };
            }",
        ),
        (
            "same",
            "inputs: { n: input(number(), 1) }, outputs: { n: number() }",
        ),
        (
            "both",
            "inputs: { a: optional(any()), b: optional(any()) }, outputs: () =>
                ({ v: typeOf('a')?.type === 'number' && typeOf('b')?.type === 'string' ? texture() : number() })",
        ),
        (
            "endless",
            "inputs: { a: optional(any()) }, outputs() { while (typeOf('a')) Bun.sleepSync(1); return { v: number() }; }",
        ),
        ("shown", &format!("inputs: {{ x: texture() }}, {TOLD}")),
        ("flat", &format!("inputs: {{ x: vector(2) }}, {TOLD}")),
        ("place", &format!("inputs: {{ x: vector(3) }}, {TOLD}")),
    ]);
    let receiver = "@gemma/signals#receiver";
    let source = library_node("receiver");
    engine.register_at(receiver, &source, None).unwrap();
    let number = json!({"type": "number"});
    let deep = (0..10).fold(
        number.clone(),
        |items, _| json!({"type": "array", "items": items}),
    );
    let gives = |of: &Value| json!({"kind": "gives", "settings": {"of": of}});
    let dye = json!({"kind": "dye"});
    let vector = json!({"type": "vector", "items": number, "length": 3});
    let row = json!({"kind": "row", "inputs": {"in0": "s.v", "in1": "t.v"}});
    let short = json!({"kind": "row", "inputs": {"in0": "s.v"}});
    let same = json!({"kind": "same", "inputs": {"n": "s.v"}});
    let graphs = [
        (
            json!({"s": dye, "t": gives(&vector), "m": row, "e": {"kind": "place", "inputs": {"x": "m.one"}}}),
            true,
        ),
        (
            json!({"s": gives(&deep), "m": same, "e": {"kind": "same", "inputs": {"n": "m.n"}}}),
            true,
        ),
        (
            json!({"s": gives(&number), "m": short, "e": {"kind": "flat", "inputs": {"x": "m.all"}}}),
            true,
        ),
        (
            json!({"s": dye, "e": {"kind": "place", "inputs": {"x": "s.v"}}}),
            true,
        ),
        (
            json!({"s": dye, "m": same, "e": {"kind": "place", "inputs": {"x": "m.n"}}}),
            false,
        ),
        (
            json!({"m": {"kind": "both"}, "e": {"kind": "shown", "inputs": {"x": "m.v"}}}),
            true,
        ),
        (
            json!({"m": {"kind": "same"}, "e": {"kind": "shown", "inputs": {"x": "m.n"}}}),
            false,
        ),
        (
            json!({
                "m": {"kind": receiver, "settings": {"receives": "channel:a"}},
                "e": {"kind": "shown", "inputs": {"x": "m.value"}},
            }),
            true,
        ),
        (
            json!({"m": {"kind": "endless"}, "e": {"kind": "shown", "inputs": {"x": "m.v"}}}),
            true,
        ),
    ];
    for (nodes, fits) in graphs {
        let specs = engine.check(&graph(nodes.clone()));
        assert_eq!(specs.is_ok(), fits, "{nodes}: {:?}", specs.err());
    }
}

#[test]
fn an_interrupted_trial_cannot_change_the_running_node() {
    let engine = engine(&[(
        "trial",
        r#"
        inputs: { x: optional(any()) },
        outputs() {
            if (typeOf("x")) globalThis.tried = true;
            while (typeOf("x")?.type === "boolean") Bun.sleepSync(1);
            return { v: boolean() };
        },
        execute: () => ({ v: !!typeOf("x") || !!globalThis.tried })
    "#,
    )]);
    let mut live = engine.live(&graph(json!({"n":{"kind":"trial"}}))).unwrap();
    assert_eq!(seen(&mut live, "n")["v"], false);
}

#[test]
fn a_setting_read_only_before_trying_inputs_changes_the_offer() {
    let mut engine = engine(&[(
        "choice",
        r#"
        settings: { enabled: setting(boolean(), false) },
        inputs: { a: optional(number()), b: optional(number()) },
        outputs(m) {
            if (typeOf("a")) return { v: number() };
            return { v: m.enabled && typeOf("b") ? boolean() : number() };
        }
    "#,
    )]);
    for enabled in [false, true, false] {
        let config = Values::from([("enabled".into(), json!(enabled))]);
        let spec = engine.resolve("choice", &config).unwrap();
        assert_eq!(spec.gives("v", &gemma::Shape::Boolean), enabled);
    }
}

fn with_input(kind: &str, input: &str) -> Engine {
    let mut engine = engine(&[("source", input)]);
    engine.register_at(kind, &library_node(kind), None).unwrap();
    engine
}

#[test]
fn a_removed_record_leaves_the_saved_field_open_to_a_different_kind() {
    let engine = with_input("pick", "outputs: { data: struct({ Value: boolean() }) }");
    let mut nodes = json!({
        "s":{"kind":"source"},
        "p":{"kind":"pick","settings":{"picks":[{"port":"v","path":["Value"],"type":"number","lists":0}]}}
    });
    let empty = graph(nodes.clone());
    let mut live = engine.live(&empty).unwrap();
    let first = live.interfaces()["p"].clone();
    assert!(first.gives("v", &gemma::Shape::Boolean));
    nodes["p"]["inputs"] = json!({"data":"s.data"});
    live.update(&graph(nodes)).unwrap();
    assert_eq!(live.interfaces()["p"].outputs["v"], gemma::Shape::Boolean);
    live.update(&empty).unwrap();
    assert_eq!(live.interfaces()["p"], first);
}

#[test]
fn an_input_can_change_its_declaration_when_the_source_becomes_known() {
    let mut engine = with_input(
        "linear-interpolate",
        "inputs: { x: optional(any()) }, outputs: () => ({ v: typeOf('x') ?? any(), p: number() })",
    );
    let specs = engine
        .check(&graph(json!({
            "s":{"kind":"source"},
            "n":{"kind":"linear-interpolate","inputs":{"progress":"s.p","toHigh":"s.v"}}
        })))
        .unwrap();
    assert!(specs["n"].gives("result", &gemma::Shape::Sound));
}

#[test]
fn unknown_items_can_still_spread_over_color_components() {
    let mut engine = with_input(
        "trig",
        "inputs: { x: array(any()) }, outputs: () => ({ v: array(typeOf('x')?.items ?? any()) })",
    );
    let specs = engine
        .check(&graph(json!({
            "s":{"kind":"source"},
            "n":{"kind":"trig","inputs":{"angle":"s.v"}}
        })))
        .unwrap();
    assert!(specs["n"].gives(
        "result",
        &gemma::Shape::vector(Some(4), Some("color".into()))
    ));
}

#[test]
fn spreading_numbers_cannot_make_them_boolean() {
    let mut engine = with_input(
        "list",
        "inputs: { low: number(), high: number() }, outputs: { v: number() }",
    );
    engine
        .register_at("button", "export default {outputs:{b:boolean()}}", None)
        .unwrap();
    let specs = engine.check(&graph(json!({
        "s":{"kind":"source"}, "b":{"kind":"button"},
        "n":{"kind":"list","inputs":{"in0":"b.b","in1":"s.v"}}
    })));
    let error = specs.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Item 1 is a number, but item 0 is true or false")
    );
    assert!(matches!(
        error,
        gemma::Error::Graph(gemma::GraphError::Complaint { open: false, .. })
    ));
}

#[test]
fn more_rows_cannot_shorten_an_existing_list() {
    let mut engine = with_input("list", "outputs: { v: number() }");
    let color = gemma::Shape::vector(Some(4), Some("color".into()));
    for count in [1, 2, 3, 4, 5, 6, 12, 16] {
        let rows: Value = (0..count)
            .map(|i| (format!("in{i}"), json!("s.v")))
            .collect();
        let specs = engine
            .check(&graph(
                json!({"s":{"kind":"source"},"n":{"kind":"list","inputs":rows}}),
            ))
            .unwrap();
        assert_eq!(specs["n"].gives("value", &color), count <= 4, "{count}");
    }
}
