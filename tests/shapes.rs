use crate::fixture::Fixture;
use gemma::{Engine, Error, Graph, GraphError, Shape, Values};
use serde_json::{Value, json};

fn pipeline() -> Graph {
    serde_json::from_value(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"transform","inputs":{"points":"a.particles"}}
    }}))
    .unwrap()
}

#[test]
fn structural_connections_preserve_metadata_in_compiled_and_editor_plans() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture("source", include_str!("fixtures/particles.js"))
        .unwrap();
    engine
        .fixture("transform", include_str!("fixtures/translate.js"))
        .unwrap();
    let graph = pipeline();
    let interfaces = engine.check(&graph).unwrap();
    let source = &interfaces["a"].outputs["particles"];
    let input = &interfaces["b"].inputs["points"];
    assert!(input.accepts(source));
    assert!(!source.accepts(input));
    assert_eq!(&interfaces["b"].outputs["translated"], source);
    let serialized = serde_json::to_value(source).unwrap();
    assert_eq!(serialized["length"], 2);
    let tags = ["A", "hot", "cold"].map(|word| json!({"type": "literal", "literal": word}));
    assert_eq!(
        serialized["items"]["fields"]["tag"],
        json!({
            "type": "optional",
            "optional": {"type": "array", "length": 2, "items": {"type": "union", "union": tags}}
        })
    );
    let mut plan = engine.compile(&graph).unwrap();
    let outputs = plan.run().unwrap();
    let mut expected = outputs["a"]["particles"].clone();
    expected[0]["position"] = json!([1, 1, 0]);
    expected[1]["position"] = json!([2, 2, 3]);
    assert_eq!(outputs["b"]["translated"], expected);
    drop(plan);
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["b".into()]).unwrap();
    assert_eq!(live.results()["b"]["translated"], expected);
    let mut open = graph.clone();
    open.connections.clear();
    live.update(&open).unwrap();
    assert_eq!(live.interfaces()["b"].outputs["translated"], Shape::Any);
    live.refresh(&["b".into()]).unwrap();
    assert!(!live.results()["b"].contains_key("translated"));
    live.update(&graph).unwrap();
    assert_eq!(&live.interfaces()["b"].outputs["translated"], source);
}

#[test]
fn graph_rejects_missing_fields_even_when_the_source_would_return_null() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            "export default class { static test = 'out particles:record(position:vector3)[]'; }",
        )
        .unwrap();
    engine.fixture("transform", "export default class { static test = 'in points:record(position:vector3,mass:number)[]'; }").unwrap();
    assert!(matches!(
        engine.check(&pipeline()),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
}

#[test]
fn directional_assignability() {
    use Shape::{Boolean, Number, String};
    let word = |text: &str| Shape::Literal {
        literal: gemma::Literal::String(text.into()),
    };
    let digit = |n: u32| Shape::Literal {
        literal: gemma::Literal::Number(n.into()),
    };
    let either = |a, b| Shape::Union { union: vec![a, b] };
    let optional = |value: Shape| Shape::Optional {
        optional: value.into(),
    };
    let record = |fields| Shape::Record {
        fields,
        index: None,
        name: None,
        word: None,
    };
    let vector = Shape::vector(None, None);
    let two = Shape::vector(Some(2), None);
    let base = record([("p".into(), vector.clone())].into());
    let mass = |p, mass| record([("p".into(), p), ("mass".into(), mass)].into());
    let rich = mass(two.clone(), Number);
    let mixed = either(String, Number);
    let pair = |item| Shape::array(item, Some(2));
    let triple = |item| Shape::array(item, Some(3));
    let list = |item| Shape::array(item, None);
    let ports = std::collections::BTreeMap::from([
        ("base", base.clone()),
        ("rich", rich.clone()),
        ("maybe", mass(vector.clone(), optional(Number))),
        ("wrong", mass(vector.clone(), String)),
        ("required", mass(vector.clone(), Number)),
        ("nested", triple(list(base))),
        ("specific", triple(Shape::array(rich, Some(1)))),
        ("mode", either(word("up"), word("down"))),
        ("up", word("up")),
        ("text", String),
        ("mixed", mixed.clone()),
        ("subset", either(digit(1), word("a"))),
        ("n", Number),
        ("flag", Boolean),
        (
            "yes",
            Shape::Literal {
                literal: gemma::Literal::Boolean(true),
            },
        ),
        ("nothing", Shape::NULL),
        ("pair", pair(mixed)),
        ("tagged", pair(either(word("xy"), digit(7)))),
        ("two", two),
        ("nums", pair(Number)),
        ("flexible", vector),
        ("nullable", list(either(Number, Shape::NULL))),
        ("onlyNull", list(Shape::NULL)),
        (
            "maybeNull",
            record([("x".into(), either(Number, Shape::NULL))].into()),
        ),
        (
            "maybeMissing",
            record([("x".into(), optional(Number))].into()),
        ),
    ]);
    for (input, output, expected) in [
        ("base", "rich", true),
        ("rich", "base", false),
        ("nested", "specific", true),
        ("specific", "nested", false),
        ("maybe", "base", true),
        ("maybe", "rich", true),
        ("maybe", "wrong", false),
        ("required", "maybe", false),
        ("maybe", "required", true),
        ("mode", "up", true),
        ("up", "mode", false),
        ("text", "mode", true),
        ("mode", "text", false),
        ("mixed", "subset", true),
        ("subset", "mixed", false),
        ("mixed", "flag", false),
        ("flag", "yes", true),
        ("pair", "tagged", true),
        ("tagged", "pair", false),
        ("nums", "two", true),
        ("two", "nums", true),
        ("flexible", "nums", true),
        ("nums", "flexible", false),
        ("flexible", "pair", false),
        ("n", "nothing", false),
        ("nullable", "onlyNull", true),
        ("flexible", "onlyNull", false),
        ("nullable", "flexible", true),
        ("flexible", "nullable", false),
        ("maybeNull", "maybeMissing", false),
        ("maybeMissing", "maybeNull", false),
    ] {
        assert_eq!(
            ports[input].accepts(&ports[output]),
            expected,
            "{output} -> {input}"
        );
    }
    for other in [String, Shape::NULL, Shape::Undefined] {
        let output = either(Number, other.clone());
        assert_eq!(Number.takes(&output), other == Shape::Undefined);
        assert!(!list(Number).takes(&list(output.clone())));
        assert!(list(output.clone()).takes(&list(output)));
    }
    for shape in ports.values() {
        assert_eq!(
            &serde_json::from_value::<Shape>(serde_json::to_value(shape).unwrap()).unwrap(),
            shape
        );
    }
}

#[test]
fn strict_struct_tuple_and_union_values_distinguish_omission_from_null() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "data",
            r#"
        export default class {
          static test = 'in value:unknown; out data:{"type":"array","items":{"type":"struct","fields":{"kind":{"type":"literal","literal":"note"},"pair":{"type":"array","items":{"type":"union","union":[{"type":"string"},{"type":"number"}]},"length":2},"flag":{"type":"optional","optional":{"type":"boolean"}},"label":{"type":"optional","optional":{"type":"union","union":[{"type":"string"},{"type":"literal","literal":null}]}},"mood":{"type":"optional","optional":{"type":"choice","union":[{"type":"literal","literal":"Calm"},{"type":"literal","literal":"Loud"}]}},"sample":{"type":"union","union":[{"type":"vector","items":{"type":"number"},"length":2},{"type":"literal","literal":null}]}}}}';
          execute({ value }) { return {data:value&&value.map(note=>({...note}))}; }
      }
    "#,
        )
        .unwrap();
    let mut run = |value| {
        engine.execute(
            "data",
            &Values::new(),
            &Values::from([("value".into(), value)]),
        )
    };
    let value = json!([{"kind":"note","pair":["a",2],"sample":null},
                       {"kind":"note","pair":["b",3],"flag":false,"label":null,"sample":[1,2]}]);
    assert_eq!(run(value.clone()).unwrap()["data"], value);
    assert!(run(Value::Null).is_err());
    for (name, bad, reason) in [
        ("flag", json!(null), "expected boolean"),
        ("kind", json!("other"), "expected literal"),
        ("label", json!(5), "no union member"),
        (
            "mood",
            json!("loud"),
            r#"expected "Calm" or "Loud", got "loud""#,
        ),
        ("pair", json!(["a", false]), "pair[1]"),
        ("pair", json!(["a", 1, 2]), "expected length 2"),
        ("sample", json!([1, null]), "sample[1]"),
    ] {
        let mut data = value.clone();
        data[0][name] = bad;
        let error = run(data).unwrap_err().to_string();
        assert!(
            error.contains("outputs.data[0]") && error.contains(reason),
            "{error}"
        );
    }
    let mut more = value.clone();
    more[0]["surplus"] = json!(0);
    assert_eq!(run(more.clone()).unwrap()["data"], more);
    let err = run(json!([{"kind":"note","pair":["a",2]}]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("missing sample"), "{err}");
}

#[test]
fn input_roles_follow_the_declaration() {
    use gemma::Role::{Optional, Override, Required};
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "roles",
            r#"export default class {
              row = 0;
              gain = 1;
              reset = false;
              cost = [1];
              static test = 'fields row:number gain:number reset:boolean cost:number[]; in row plain:number gain index?:number trigger:boolean reset? in*?:number case*1:unknown|unknown[] cost*?:number';
          }"#,
        )
        .unwrap();
    engine
        .fixture(
            "n",
            "export default class { static test = 'out n:number'; }",
        )
        .unwrap();
    let graph: Graph = serde_json::from_value(json!({"nodes":{
        "n":{"kind":"n"},
        "r":{"kind":"roles","inputs":{"in0":"n.n"}}
    }}))
    .unwrap();
    let interface = engine.check(&graph).unwrap().remove("r").unwrap();
    for (name, role) in [
        ("plain", Required),
        ("gain", Override),
        ("index", Optional),
        ("trigger", Required),
        ("reset", Override),
        ("in0", Optional),
        ("case0", Required),
        ("cost0", Override),
    ] {
        assert!(interface.inputs.contains_key(name), "{name}");
        assert_eq!(interface.role(name), role, "{name}");
    }
    for (name, role) in [("in", Optional), ("cost", Optional)] {
        assert_eq!(interface.groups[name].role, role, "{name}");
    }
}
