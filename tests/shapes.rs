use gemma::{Engine, Error, Graph, GraphError, Shape, Values};
use serde_json::{Value, json};

fn pipeline() -> Graph {
    serde_json::from_value(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"transform","inputs":{"points":"a.particles"}}
    }}))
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
      export default {
        outputs: () => ({particles:array(struct({position:vector(3)}),2)}),
        execute:()=>null}
    "#,
        )
        .await
        .unwrap();
    engine
        .register(
            "transform",
            r#"
      export default {inputs: () => ({ points:array(struct({position:vector(3),mass:number()})) }),
        outputs: () => ({}),execute:()=>({})}
    "#,
        )
        .await
        .unwrap();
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
      import { literal } from "@gemma/core/internal.ts";
      const base = struct({p:vector()});
      const rich = struct({p:vector(2),mass:number()});
      export default {outputs: () => ({
        base,rich, maybe:struct({p:vector(),mass:optional(number())}),
        wrong:struct({p:vector(),mass:string()}),
        required:struct({p:vector(),mass:number()}),
        nested:array(array(base),3), specific:array(array(rich,1),3),
        mode:union(literal("up"),literal("down")),up:literal("up"), text:string(),
        mixed:union(string(),number()), subset:union(literal(1),literal("a")),
        n:number(), flag:boolean(), yes:literal(true), nothing:literal(null),
        pair:array(union(string(),number()),2), tagged:array(union(literal("xy"),literal(7)),2),
        two:vector(2), nums:array(number(),2),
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
        ("nums", "two", true),
        ("two", "nums", true),
        ("flexible", "nums", true),
        ("nums", "flexible", false),
        ("flexible", "pair", false),
        ("n", "nothing", true),
        ("nullable", "onlyNull", true),
        ("flexible", "onlyNull", true),
        ("nullable", "flexible", true),
        ("flexible", "nullable", true),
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
        import { literal } from "@gemma/core/internal.ts";
        const Note = struct({
          kind:literal("note"), pair:array(union(string(),number()),2), flag:optional(boolean()),
          label:optional(union(string(),literal(null))), mood:optional(choice("Calm","Loud")), sample:union(vector(2),literal(null))
        });
        export default {settings: { value: setting(any()) },outputs: () => ({data:array(Note)}),
          execute:({ value })=>({data:value&&value.map(note=>({...note}))})}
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

#[tokio::test]
async fn invalid_shape_compositions_are_rejected_before_execution() {
    let mut engine = Engine::new().unwrap();
    for (i, shape) in [
        "optional(number())",
        "array(optional(number()))",
        "struct({x:optional(optional(string()))})",
        "union()",
        "literal({})",
        "literal(Infinity)",
        "array(number(),-1)",
        "{type:'literal',literal:[]}",
        "{type:'union',union:[]}",
        "{fields:{}}",
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("bad{i}");
        engine
            .register(
                &kind,
                format!("import {{ literal }} from '@gemma/core/internal.ts'; export default {{outputs: () => ({{x:{shape}}}), execute:()=>null}}"),
            )
            .await
            .unwrap();
        assert!(engine.resolve(&kind, &Values::new()).is_err(), "{shape}");
    }
}

#[tokio::test]
async fn input_roles_follow_the_declaration() {
    use gemma::Role::{Optional, Override, Required};
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "roles",
            r#"export default {
              settings: { row: setting(number(), 0) },
              inputs: {
                plain: number(),
                gain: input(number(), 1),
                index: input(optional(number()), null, ""),
                trigger: input(boolean(), null, ""),
                reset: input(optional(boolean()), false, ""),
                in: () => input(optional(number()), null),
                case: i => input(i < 1 ? union(any(), array(any())) : optional(union(any(), array(any()))), null, ""),
                cost: i => input(i < 1 ? number() : optional(number()), 1, ""),
              },
            }"#,
        )
        .await
        .unwrap();
    engine
        .register("n", "export default { outputs: { n: number() } }")
        .await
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
    for (name, role) in [("in", Optional), ("cost", Override)] {
        assert_eq!(interface.groups[name].role, role, "{name}");
    }
}
