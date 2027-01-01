use crate::common::{graph, library_node};
use crate::fixture::Fixture;
use gemma::{Engine, LiveGraph, Shape, Values};
use serde_json::{Value, json};

fn engine(kinds: &[(&str, &str)]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for (kind, body) in kinds {
        let source = format!("export default class {{ {body} }}");
        engine.fixture(kind, source).unwrap();
    }
    engine
}

fn ran(engine: &mut Engine, nodes: Value, id: &str) -> Values {
    let ran = engine.compile(&graph(nodes)).unwrap().run();
    ran.unwrap()[id].clone()
}

fn seen(live: &mut LiveGraph, id: &str) -> Value {
    live.step().unwrap();
    live.refresh(&[id.to_owned()]).unwrap();
    assert_eq!(live.errors().get(id), None);
    json!(live.results()[id])
}

const GIVES: (&str, &str) = (
    "gives",
    "static test = 'fields v:number; in v; out v:number'; v = 1; execute(row) { return row; }",
);
const TOLD: &str = "execute(row) { return { told: JSON.stringify(row) }; }";

#[test]
fn inference_uses_saved_values_on_numbered_inputs_inside_a_group() {
    let graph = graph(json!({
        "group": {
            "inputs": {"first": null},
            "outputs": {"list": "items.value"},
            "nodes": {
                "items": {
                    "kind": "@gemma/basics#list",
                    "inputs": {"in0": "in.first"},
                    "values": {"in0": 33}
                }
            }
        }
    }));
    let mut engine = crate::common::shipped().engine(&graph).unwrap();
    let nodes = engine.check(&graph).unwrap();
    let ports = graph.interfaces(&graph.routes().unwrap(), &nodes);
    assert_eq!(
        ports["group"].outputs["list"],
        Shape::array(Shape::Number, None)
    );
    let wired = nodes["items"].with_input("in0", &Shape::String).unwrap();
    assert_eq!(wired.outputs["value"], Shape::array(Shape::String, None));
}

#[test]
fn a_cable_is_refused_in_advance_only_if_no_other_cable_could_make_it_fit() {
    let graph = graph(json!({
        "vector": {"kind": "@gemma/basics#vector"},
        "list": {"kind": "@gemma/basics#list"},
        "text": {"kind": "@gemma/basics#text"},
        "move": {"kind": "@gemma/scene#transform"}
    }));
    let engine = crate::common::shipped().engine(&graph).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut unplaced = |kind: &str| live.template(kind, &[]).unwrap().0;
    let taker = unplaced("@gemma/scene#transform");
    let mut could = |name: &str| {
        let giver = unplaced(&format!("@gemma/basics#{name}"));
        let output = giver.outputs.keys().next().unwrap();
        giver.could_feed(output, &taker, "position")
    };
    assert!(could("vector"));
    assert!(!could("list"));
    assert!(!could("text"));
}

#[test]
fn a_saved_value_that_does_not_fit_gives_way_to_the_first_one() {
    let mut engine = engine(&[
        GIVES,
        (
            "reveals",
            &format!(
                "static test = 'fields v:number; in x:unknown v; out told:string'; v = 4; {TOLD}"
            ),
        ),
        (
            "held",
            &format!("static test = 'fields x:number(,5); in x; out told:string'; x = 1; {TOLD}"),
        ),
    ]);
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "reveals", "values": {"v": "eleven"}, "inputs": {"x": "s.v"}},
    });
    assert_eq!(ran(&mut engine, nodes, "n")["told"], r#"{"x":1,"v":4}"#);
    let nodes = json!({"n": {"kind": "held", "values": {"x": 10}}});
    assert_eq!(ran(&mut engine, nodes, "n")["told"], r#"{"x":5}"#);
}

#[test]
fn what_is_not_declared_now_brings_nothing_and_comes_back() {
    let engine = engine(&[
        GIVES,
        (
            "typed",
            &format!(
                "static test = 'fields x:number; in v:number x; out told:string'; x = 3; {TOLD}"
            ),
        ),
    ]);
    let nodes = |kind: &str| {
        graph(json!({
            "s": {"kind": "gives"},
            "n": {"kind": kind, "values": {"x": 12}, "inputs": {"v": "s.v"}},
        }))
    };
    let mut live = engine.live(&nodes("typed")).unwrap();
    live.fixture(
        "edited",
        format!("export default class {{ static test = 'in v:number; out told:string'; {TOLD} }}"),
    )
    .unwrap();
    for (kind, told) in [
        ("typed", r#"{"v":1,"x":12}"#),
        ("edited", r#"{"v":1}"#),
        ("typed", r#"{"v":1,"x":12}"#),
    ] {
        live.update(&nodes(kind)).unwrap();
        assert_eq!(seen(&mut live, "n")["told"], told);
    }
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "edited", "values": {"nowhere": 3}, "inputs": {"gone": "s.v", "v": "s.nowGone"}},
    });
    live.update(&graph(nodes)).unwrap();
    assert_eq!(seen(&mut live, "n"), json!({}));
    assert_eq!(live.interfaces()["s"].name(false, "nowGone"), "Now gone");
    live.fixture(
        "group",
        format!(
            "export default class {{
        static test = 'fields yes:boolean z:number; in yes z row*1:number; out told:string';
        yes = true; z = 123; {TOLD}
    }}"
        ),
    )
    .unwrap();
    let nodes = json!({
        "s": {"kind": "gives"},
        "n": {"kind": "group", "values": {"row": 3}, "inputs": {"yes": "s.v", "row": "s.v", "row0": "s.v"}},
    });
    live.update(&graph(nodes)).unwrap();
    assert_eq!(
        seen(&mut live, "n")["told"],
        r#"{"yes":true,"z":123,"row":[1]}"#
    );
}

#[test]
fn a_union_takes_what_one_of_its_types_takes() {
    let mut engine = engine(&[(
        "places",
        "static test = 'in x:number|points(position:vector3,ink?:color); out x:number[]';
        execute({ x }) {
            return { x: [x.position.length, x.ink.length, x.ink[399], x.speed[99]] };
        }",
    )]);
    for (kind, input) in [
        ("two", "vector2"),
        ("twos", "vector2[]"),
        ("numbers", "number[]"),
        (
            "near",
            r#"{"type":"union","union":[{"type":"number","min":0,"max":1},{"type":"vector","items":{"type":"number"},"length":2,"min":2,"max":8}]}"#,
        ),
        ("parts", "record(a:number(,1))|record(b:number(,2))"),
        ("grows", "record(a:number)|record(a:number,b:number)"),
        ("words", "string"),
        ("tinted", "color"),
        ("position", "color|vector3"),
        ("colors", "(color|null)[]"),
        ("four", "vector4"),
        ("three", "vector3"),
    ] {
        let code = format!(
            "export default class {{
                static test = 'in x:{input}; out x:unknown';
                execute(row) {{ return row; }}
            }}"
        );
        engine.fixture(kind, code).unwrap();
    }
    for (i, (value, of, kind, x)) in [
        (json!([2, 3, 4]), "vector3", "position", json!([2, 3, 4])),
        (json!([3, 2]), "vector2|vector3", "two", json!([3, 2])),
        (json!([3, 2, 1]), "vector2|vector3", "two", json!([3, 2])),
        (
            json!([[3, 2, 1]]),
            "(vector2|vector3)[]",
            "twos",
            json!([[3, 2]]),
        ),
        (
            json!([1, 2]),
            "number[]|boolean[]",
            "numbers",
            json!([1, 2]),
        ),
        (json!([-5, 20]), "vector2", "near", json!([2, 8])),
        (json!({"b": 5}), "unknown", "parts", json!({"b": 2})),
        (
            json!({"a": 1, "b": 2}),
            "unknown",
            "grows",
            json!({"a": 1, "b": 2}),
        ),
        (
            json!(1.0000000000000002),
            "number",
            "words",
            json!("1.0000000000000002"),
        ),
        (
            json!([1, 0.5, 0]),
            "vector3",
            "tinted",
            json!([1, 0.5, 0, 1]),
        ),
        (
            json!([1, 0.5, 0]),
            "unknown",
            "tinted",
            json!([1, 0.5, 0, 1]),
        ),
        (
            json!([[0, 1, 0], null, [1, 0, 0]]),
            "(vector3|null)[]",
            "colors",
            json!([[0, 1, 0, 1], null, [1, 0, 0, 1]]),
        ),
        (
            json!({"length":100,"position":vec![2;300],"ink":vec![0.5;300],"speed":vec![7;100]}),
            "points(position:vector3,ink:vector3,speed:number)",
            "places",
            json!([300, 400, 1, 7]),
        ),
        (
            json!([2, -3, 0, 1.4]),
            "vector4",
            "tinted",
            json!([1, 0, 0, 1]),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let source = format!("source{i}");
        let code = format!(
            "export default class {{
                static test = 'fields v:unknown; out v:{of}';
                v = 0;
                execute() {{ return {{ v: this.v }}; }}
            }}"
        );
        engine.fixture(&source, code).unwrap();
        let nodes = json!({
            "s": {"kind": source, "values":{"v":value}},
            "n": {"kind": kind, "inputs": {"x": "s.v"}},
        });
        assert_eq!(ran(&mut engine, nodes, "n")["x"], x, "{kind}");
    }
    engine
        .register_at("color", &library_node("color"), None)
        .unwrap();
    let nodes = json!({
        "c": {"kind": "color", "values": {"alpha": true, "opacity": 0.2}},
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
            "static test = 'out v:record(a:number)'; execute() { return { v: { a: 1, extra: 2 } }; }",
        ),
        (
            "frozen",
            "static test = 'out v:record(a:number)'; execute() { return { v: Object.freeze({ a: 1, extra: 2 }) }; }",
        ),
        (
            "more",
            "static test = 'out v:record(a:number,extra:number)[]'; execute() { return { v: [{ a: 1, extra: 2 }] }; }",
        ),
        (
            "less",
            "static test = 'in x:record(a:number)[]; out x:unknown'; execute({ x }) { return { x: x[0] }; }",
        ),
        (
            "maybe",
            "static test = 'out v:record(x?:number)'; execute() { return { v: {} }; }",
        ),
        ("needs", "static test = 'in x:record(x:unknown)';"),
        (
            "saved",
            "static test = 'fields kept:record(a:number); in kept; out v:record(a:number)'; kept = { a: 0 }; execute({ kept }) { return { v: kept }; }",
        ),
    ]);
    let kept = json!({"a": 2, "nested": {"ids": [1, null, 3]}});
    let nodes = json!({"n": {"kind": "saved", "values": {"kept": kept}}});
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
fn every_result_kind_must_fit_the_cable() {
    let mut engine = engine(&[
        (
            "either",
            "static test = 'fields x:string|color; in x; out y:string|color';
            x = [1, 0.5, 0.25, 0.75];
            execute({ x }) { return { y: x }; }",
        ),
        (
            "word",
            &format!("static test = 'in x:string; out told:string'; {TOLD}"),
        ),
        (
            "place",
            &format!("static test = 'in x:vector3; out told:string'; {TOLD}"),
        ),
        (
            "some",
            "static test = 'fields x:number|boolean[]; in x; out y:number|boolean[]';
            x = 3;
            execute({ x }) { return { y: x }; }",
        ),
        (
            "yes",
            &format!("static test = 'in x:boolean; out told:string'; {TOLD}"),
        ),
        (
            "number",
            "static test = 'in x:number; out x:number'; execute(row) { return row; }",
        ),
        (
            "gives",
            "static test = 'out v:string'; execute() { return { v: 'hi' }; }",
        ),
    ]);
    let wire = |v: Value, kind: &str| {
        json!({
            "s": {"kind": "some", "values": {"x": v}},
            "n": {"kind": kind, "inputs": {"x": "s.y"}},
        })
    };
    assert!(engine.check(&graph(wire(json!(3), "yes"))).is_err());
    assert!(
        engine
            .check(&graph(wire(json!([true, false]), "number")))
            .is_err()
    );
    let nodes = json!({
        "e": {"kind": "either"},
        "p": {"kind": "place", "inputs": {"x": "e.y"}},
    });
    assert!(engine.check(&graph(nodes)).is_err());
    let nodes = json!({
        "s": {"kind": "gives"},
        "e": {"kind": "either", "inputs": {"x": "s.v"}},
        "w": {"kind": "word", "inputs": {"x": "e.y"}},
    });
    assert!(engine.check(&graph(nodes)).is_err());
}

#[test]
fn what_fits_at_the_end_can_be_connected_in_every_order() {
    let mut engine = engine(&[
        ("picture", "static test = 'out v:texture';"),
        ("point", "static test = 'out v:vector3';"),
        ("sound", "static test = 'out v:sound';"),
        ("row", "static test = 'in in*?:T; out all:T[]';"),
        ("first", "static test = 'in list:T[]; out item:T';"),
        ("pass", "static test = 'in n:T; out n:T';"),
        ("shown", "static test = 'in x:texture';"),
        ("place", "static test = 'in x:vector3';"),
    ]);
    let texture = json!({"type": "texture"});
    let vector = json!({"type": "vector", "items": {"type": "number"}, "length": 3});
    let chains = [
        (
            "picture",
            &texture,
            "shown",
            ["row", "first"],
            ["in0", "list", "x"],
            ["v", "all", "item"],
        ),
        (
            "point",
            &vector,
            "place",
            ["pass", "pass"],
            ["n", "n", "x"],
            ["v", "n", "n"],
        ),
    ];
    for (source, of, end, [one, two], inputs, outputs) in chains {
        let kinds = [("s", source), ("a", one), ("b", two), ("e", end)];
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
            for (count, at) in order.into_iter().enumerate() {
                let from = format!("{}.{}", kinds[at].0, outputs[at]);
                nodes[kinds[at + 1].0]["inputs"] = json!({inputs[at]: from});
                let specs = engine.check(&graph(nodes.clone()));
                assert!(specs.is_ok(), "{end} {order:?} {count}: {:?}", specs.err());
            }
            let specs = engine.check(&graph(nodes.clone())).unwrap();
            assert_eq!(&json!(specs["b"].outputs[outputs[2]]), of);
            nodes["s"]["kind"] = json!("sound");
            assert!(engine.check(&graph(nodes)).is_err());
        }
    }
}

fn with_input(kind: &str, input: &str) -> Engine {
    let mut engine = engine(&[("source", input)]);
    engine.register_at(kind, &library_node(kind), None).unwrap();
    engine
}

#[test]
fn a_removed_record_leaves_the_saved_field_open_to_a_different_kind() {
    let mut engine = with_input(
        "get-from-record",
        "static test = 'out data:record(Value:boolean)'; execute() { return { data: { Value: true } }; }",
    );
    engine.fixture("first", library_node("first")).unwrap();
    let mut nodes = json!({
        "s":{"kind":"source"},
        "p":{"kind":"get-from-record","values":{"picks":[{"port":"v","path":["Value"],"type":"number","lists":0}]}},
        "read":{"kind":"first","inputs":{"a":"p.value0"}}
    });
    let empty = graph(nodes.clone());
    let mut live = engine.live(&empty).unwrap();
    let first = live.interfaces()["p"].clone();
    assert_eq!(first.outputs["value0"], gemma::Shape::Any);
    assert!(seen(&mut live, "p").get("value0").is_none());
    nodes["p"]["inputs"] = json!({"data":"s.data"});
    live.update(&graph(nodes)).unwrap();
    assert_eq!(seen(&mut live, "p")["value0"], true);
    live.update(&empty).unwrap();
    assert_eq!(live.interfaces()["p"], first);
    assert!(seen(&mut live, "p").get("value0").is_none());
}

#[test]
fn a_list_does_not_treat_numbers_as_booleans() {
    let mut engine = with_input(
        "list",
        "static test = 'out b:boolean n:number'; execute() { return { b: true, n: 1 }; }",
    );
    let nodes = json!({
        "s":{"kind":"source"},
        "n":{"kind":"list","inputs":{"in0":"s.b","in1":"s.n"}}
    });
    assert_eq!(ran(&mut engine, nodes, "n")["value"], json!([true, 1]));
}

#[test]
fn compiled_ports_keep_their_labels_and_survive_a_failed_constructor() {
    let mut engine = Engine::new().unwrap();
    let signature = serde_json::from_str(include_str!("fixtures/signature.json")).unwrap();
    let source = r#"export default class {
        count = 4;
        constructor(id) {
            if (id === "fail") throw Error("cannot make");
            if (id === "double") this.count *= 2;
        }
        execute({ count }) { return {result: [count]}; }
    }"#;
    engine
        .register_signed_at("fixed", source, None, Some(&signature))
        .unwrap();
    let mut graph = graph(json!({"x": {"kind":"fixed","values":{"count":"bad"}}}));
    let specs = engine.check(&graph).unwrap();
    let spec = &specs["x"];
    assert_eq!(spec.written("count"), Some(&json!("bad")));
    assert_eq!(spec.locals["count"], 4);
    assert_eq!(spec.words.inputs["list"], "Items to repeat.");
    assert_eq!(spec.role("list"), gemma::Role::Required);
    assert_eq!(spec.labels.inputs["count"], "Copies");
    assert_eq!(
        engine.compile(&graph).unwrap().run().unwrap()["x"]["result"],
        json!([4])
    );
    graph.nodes[0].args.insert("id".into(), json!("double"));
    assert_eq!(
        engine.compile(&graph).unwrap().run().unwrap()["x"]["result"],
        json!([8])
    );
    graph.nodes[0].args.insert("id".into(), json!("fail"));
    assert!(
        engine.check(&graph).unwrap()["x"]
            .outputs
            .contains_key("result")
    );
}

#[test]
fn several_keeps_holes_but_not_the_free_socket() {
    let mut engine = Engine::new().unwrap();
    let source = r#"import { rowKeys } from "@gemma/core/internal.ts";
        export default class {
            static test = 'in layer*1?:number; out item*3:number count:number';
            execute({layer}) {
                const names = rowKeys("layer");
                return {
                    item: layer.map((value, i) => value === undefined ? -1 : names[i] === "layer2" ? value * 2 : value),
                    count: layer.length
                };
            }
        }"#;
    engine.fixture("stack", source).unwrap();
    let empty = ran(&mut engine, json!({"x":{"kind":"stack"}}), "x");
    assert_eq!(empty["item0"], json!(-1));
    let mut graph = graph(
        json!({"x":{"kind":"stack","values":{"layer2": 8,"layer0":2},"inputs":{"layer1":null}}}),
    );
    let specs = engine.check(&graph).unwrap();
    assert_eq!(
        specs["x"].groups["layer"].members,
        ["layer0", "layer1", "layer2"]
    );
    assert_eq!(
        specs["x"].output_groups["item"].members,
        ["item0", "item1", "item2"]
    );
    let result = engine.compile(&graph).unwrap().run().unwrap();
    assert_eq!(
        json!(result["x"]),
        json!({"count":3,"item0":2,"item1":-1,"item2":16})
    );
    graph.nodes[0].open.remove("layer1");
    let specs = engine.check(&graph).unwrap();
    assert_eq!(specs["x"].groups["layer"].members, ["layer0", "layer2"]);
    let result = engine.compile(&graph).unwrap().run().unwrap();
    assert_eq!(json!(result["x"]), json!({"count":2,"item0":2,"item1":16}));
}

#[test]
fn named_rows_keep_their_values_when_the_order_changes() {
    let mut engine = Engine::new().unwrap();
    let source = r#"import { internal } from "@gemma/core/internal.ts";
        export default class {
            static test = 'fields reverse:boolean; in parts*:unknown; out result:unknown[]';
            reverse = false;
            static [internal] = { rows({reverse}) {
                const parts = [{key:"second", label:"Two", words:"Second value", value:2}, {key:"first", value:1}];
                return {parts: reverse ? parts.reverse() : parts};
            }};
            execute({parts}) { return {result:parts}; }
        }"#;
    engine.fixture("named", source).unwrap();
    for reverse in [false, true] {
        let graph = graph(json!({"n":{"kind":"named","values":{"reverse":reverse,"first":3}}}));
        let specs = engine.check(&graph).unwrap();
        assert!(specs["n"].groups.is_empty());
        assert_eq!(specs["n"].inputs.len(), 2);
        assert_eq!(specs["n"].labels.inputs["second"], "Two");
        assert_eq!(specs["n"].words.inputs["second"], "Second value");
        let expected = if reverse { [3, 2] } else { [2, 3] };
        let result = engine.compile(&graph).unwrap().run().unwrap();
        assert_eq!(result["n"]["result"], json!(expected));
    }
}
