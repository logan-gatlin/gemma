use gemma::{Engine, Error, Graph, GraphError, Shape, Values};
use serde_json::{Value, json};

fn pipeline() -> Graph {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"source"},{"id":"b","kind":"transform"}],
        "connections":[{"from":{"node":"a","port":"particles"},"to":{"node":"b","port":"points"}}]
    }))
    .unwrap()
}

#[tokio::test]
async fn structural_connections_preserve_metadata_in_compiled_and_editor_plans() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("source", include_str!("fixtures/particles.js"))
        .await
        .unwrap();
    engine
        .register("transform", include_str!("fixtures/translate.js"))
        .await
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
    assert_eq!(
        serialized["items"]["fields"]["tag"],
        json!({
            "optional":{"tuple":["string",{"union":[{"literal":"hot"},{"literal":"cold"}]}]}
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
    assert_eq!(&live.interfaces()["b"].outputs["translated"], input);
    live.refresh(&["b".into()]).unwrap();
    assert!(live.results()["b"]["translated"].is_null());
    live.update(&graph).unwrap();
    assert_eq!(&live.interfaces()["b"].outputs["translated"], source);
}

#[tokio::test]
async fn graph_rejects_missing_fields_even_when_the_source_would_return_null() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
      export default {config:{}, inputs:()=>({}),
        outputs:()=>({particles:array(struct({position:vector(3)}),2)}),
        execute:()=>null}
    "#,
        )
        .await
        .unwrap();
    engine.register("transform",r#"
      export default {config:{}, inputs:()=>({points:array(struct({position:vector(3),mass:number()}))}),
        outputs:()=>({}),execute:()=>({})}
    "#).await.unwrap();
    assert!(matches!(
        engine.check(&pipeline()),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
}

#[tokio::test]
async fn constructors_and_directional_assignability() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "types",
            r#"
      const base = struct({p:vector()});
      const rich = struct({p:vector(2),mass:number()});
      export default {config:{},inputs:()=>({}),outputs:()=>({
        base,rich, maybe:struct({p:vector(),mass:optional(number())}),
        wrong:struct({p:vector(),mass:string()}),
        required:struct({p:vector(),mass:number()}),
        nested:array(array(base),3), specific:array(array(rich,1),3),
        mode:union(literal("up"),literal("down")),up:literal("up"), text:string(),
        mixed:union(string(),number()), subset:union(literal(1),literal("a")),
        n:number(), flag:boolean(), yes:literal(true), nothing:literal(null),
        pair:tuple(string(),number()), tagged:tuple(literal("xy"),literal(7)),
        reversed:tuple(number(),string()), two:vector(2), nums:tuple(number(),number()),
        flexible:vector(), nullable:array(union(number(),literal(null))),
        onlyNull:array(literal(null)), maybeNull:struct({x:union(number(),literal(null))}),
        maybeMissing:struct({x:optional(number())})
      }),execute:()=>null}
    "#,
        )
        .await
        .unwrap();
    let ports = engine.resolve("types", &Values::new()).unwrap().outputs;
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
        ("pair", "reversed", false),
        ("nums", "two", true),
        ("two", "nums", true),
        ("flexible", "nums", true),
        ("nums", "flexible", false),
        ("flexible", "pair", false),
        ("n", "nothing", true),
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
    for shape in ports.values() {
        assert_eq!(
            &serde_json::from_value::<Shape>(serde_json::to_value(shape).unwrap()).unwrap(),
            shape
        );
    }
}

#[tokio::test]
async fn strict_struct_tuple_and_union_values_distinguish_omission_from_null() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "data",
            r#"
        const Note = struct({
          kind:literal("note"), pair:tuple(string(),number()), flag:optional(boolean()),
          label:optional(union(string(),literal(null))), sample:union(vector(2),literal(null))
        });
        export default {config:{value:null},inputs:()=>({}),outputs:()=>({data:array(Note)}),
          execute:({ config: {value} })=>({data:value})}
    "#,
        )
        .await
        .unwrap();
    let mut run = |value| {
        engine.execute(
            "data",
            &Values::from([("value".into(), value)]),
            &Values::new(),
        )
    };
    let value = json!([{"kind":"note","pair":["a",2],"sample":null},
                       {"kind":"note","pair":["b",3],"flag":false,"label":null,"sample":[1,2]}]);
    assert_eq!(run(value.clone()).unwrap()["data"], value);
    assert_eq!(run(Value::Null).unwrap()["data"], Value::Null);
    for (name, bad, reason) in [
        ("flag", json!(null), "expected boolean"),
        ("kind", json!("other"), "expected literal"),
        ("label", json!(5), "no union member"),
        ("pair", json!(["a", false]), "pair[1]"),
        ("pair", json!(["a", 1, 2]), "expected length 2"),
        ("sample", json!([1, null]), "sample[1]"),
        ("surplus", json!(0), "unexpected surplus"),
    ] {
        let mut data = value.clone();
        data[0][name] = bad;
        let error = run(data).unwrap_err().to_string();
        assert!(
            error.contains("data.outputs.data[0]") && error.contains(reason),
            "{error}"
        );
    }
    let err = run(json!([{"kind":"note","pair":["a",2]}]))
        .unwrap_err()
        .to_string();
    assert!(err.contains("missing sample"), "{err}");
}

#[tokio::test]
async fn nested_union_dimensions_specialize_by_producer_branch() {
    let mut engine = Engine::new().unwrap();
    engine.register("source",r#"
      const variant = tag => struct({kind:literal(tag),data:optional(tuple(number(),vector()))});
      export default {config:{},inputs:()=>({}),
        outputs:()=>({particles:array(union(variant("a"),variant("b")))}),
        execute:()=>({particles:[{kind:"a",data:[1,[1,2]]},{kind:"b",data:[2,[3,4,5]]},{kind:"a"}]})}
    "#).await.unwrap();
    engine
        .register(
            "transform",
            r#"
      export default {config:{},inputs:()=>({points:array(struct({kind:string()}))}),
        outputs({ shapes: {points} }) {
          const sizes = points.items.union.map(x=>x.fields.data.optional.tuple[1].length);
          if (points.length !== "*" && (sizes[0]!==2 || sizes[1]!==3)) throw Error("wrong lengths");
          return {copy:points, first:array(number(),sizes[0])};
        },
        execute:({ inputs: {points} })=>({copy:points,first:[0]})}
    "#,
        )
        .await
        .unwrap();
    let error = engine
        .compile(&pipeline())
        .unwrap()
        .run()
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("b.outputs.first: expected length 2, got 1"),
        "{error}"
    );
}

#[tokio::test]
async fn dynamic_outputs_cannot_change_literal_or_optional_contracts() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {config:{},inputs:()=>({}),outputs:()=>({particles:vector()}),
          execute:()=>({particles:[1]})}
    "#,
        )
        .await
        .unwrap();
    engine.register("transform",r#"
        export default {config:{},inputs:()=>({points:vector()}),
          outputs:({ shapes: {points} })=>({data:struct({
            field:optional(tuple(union(literal(points.length==="*" ? "a":"b"),literal(null)),points))
          })}), execute:()=>null}
    "#).await.unwrap();
    let err = engine
        .compile(&pipeline())
        .unwrap()
        .run()
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("b.outputs.data.field.optional.tuple[0].union[0]: output shape conflicts"),
        "{err}"
    );
}

#[tokio::test]
async fn invalid_shape_compositions_are_rejected_before_execution() {
    let mut engine = Engine::new().unwrap();
    for (i, shape) in [
        "optional(number())",
        "array(optional(number()))",
        "struct({x:optional(optional(string()))})",
        "tuple(optional(string()))",
        "union()",
        "literal({})",
        "literal(Infinity)",
        "array(number(),-1)",
        "{tuple:[,]}",
        "{literal: []}",
        "{union:[]}",
        "{fields:{},tuple:[]}",
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("bad{i}");
        engine.register(&kind,format!("export default {{config:{{}}, inputs:()=>({{}}), outputs:()=>({{x:{shape}}}), execute:()=>null}}")).await.unwrap();
        assert!(engine.resolve(&kind, &Values::new()).is_err(), "{shape}");
    }
}

#[tokio::test]
async fn input_roles_follow_the_declaration_unless_a_node_states_them() {
    use gemma::Role::{Optional, Override, Required};
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "roles",
            r#"import { role } from "@gemma/core";
            export default {
              config: { row: 0, weights: {}, choices: [null, 2] },
              inputs: {
                plain: number(), gain: input(number(), 1),
                tint: input(rgb(), [0, 0, 0]), bare: rgb(),
                index: role("override", number()),
                trigger: role("required", input(boolean(), false)),
                reset: role("optional", input(boolean(), false)),
                in: variadic(number(), { weights: "weights" }),
                case: variadic(any(), { items: "choices", min: 2 }),
                extra: role("optional", variadic(number())),
              },
            }"#,
        )
        .await
        .unwrap();
    engine
        .register("n", "export default { outputs: { n: number() } }")
        .await
        .unwrap();
    let graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"n","kind":"n"},{"id":"r","kind":"roles"}],
        "connections":[
            {"from":{"node":"n","port":"n"},"to":{"node":"r","port":"in0"}},
            {"from":{"node":"n","port":"n"},"to":{"node":"r","port":"extra0"}}
        ]
    }))
    .unwrap();
    let interface = engine.check(&graph).unwrap().remove("r").unwrap();
    for (name, role) in [
        ("plain", Required),
        ("gain", Override),
        ("tint", Override),
        ("tint.g", Override),
        ("bare.g", Required),
        ("index", Override),
        ("trigger", Required),
        ("reset", Optional),
        ("in0", Required),
        ("weights.in0", Override),
        ("case0", Required),
        ("case1", Override),
        ("extra0", Optional),
    ] {
        assert!(interface.inputs.contains_key(name), "{name}");
        assert_eq!(interface.role(name), role, "{name}");
    }
    assert_eq!(interface.locals["trigger"], json!(false));

    let error = engine
        .register(
            "typo",
            r#"export default { inputs: { a: { role: "needed", port: "number" } } }"#,
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("role must be"), "{error}");
}
