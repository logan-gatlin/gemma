mod common;

use common::library_node;
use gemma::{ArrayLength, Engine, Error, Graph, GraphError, Shape, Values};
use serde_json::{Value, json};

fn graph(data: Value) -> Graph {
    serde_json::from_value(data).unwrap()
}

fn single(kind: &str) -> Graph {
    graph(json!({"nodes": [{"id": "n", "kind": kind}]}))
}

fn wire(a: &str, out: &str, b: &str, input: &str) -> Value {
    json!({"from":{"node":a,"port":out},"to":{"node":b,"port":input}})
}

fn mixer() -> (Engine, Graph) {
    let graph = graph(json!({
        "nodes": [
            {"id":"blend","kind":"@gemma/graphics#mix"},
            {"id":"warm","kind":"@gemma/graphics#color","config":{"color":[1,0,0]}},
            {"id":"cool","kind":"@gemma/graphics#color","config":{"color":[0,0,1]}}
        ],
        "connections": [
            wire("warm","color","blend","in0"),
            wire("cool","color","blend","in1")
        ]
    }));
    let project = gemma::Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    (project.engine(&graph).unwrap(), graph)
}

#[tokio::test]
async fn vector_validates_lengths_at_the_call_site() {
    let mut engine = Engine::new().unwrap();
    for length in [
        "-1",
        "1.5",
        "NaN",
        "Infinity",
        "2 ** 32",
        "'3'",
        "'*'",
        "null",
        "undefined",
    ] {
        let source = format!("vector({length});");
        let err = engine
            .register("invalid", source)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("vector length must be a non-negative integer"),
            "{length}: {err}"
        );
    }
    engine
        .register(
            "empty",
            r#"
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({ x: vector(0) }),
          execute: () => ({ x: [] })
        }"#,
        )
        .await
        .unwrap();
    let spec = engine.resolve("empty", &Values::new()).unwrap();
    assert!(matches!(
        spec.outputs["x"],
        Shape::Array {
            length: ArrayLength::Fixed(0),
            ..
        }
    ));
    let outputs = engine
        .execute("empty", &Values::new(), &Values::new())
        .unwrap();
    assert_eq!(outputs["x"], json!([]));
}

#[tokio::test]
async fn mix_grows_with_rgb_and_rgba_wires() {
    let (mut engine, mut graph) = mixer();
    let empty = engine
        .resolve("@gemma/graphics#mix", &Values::new())
        .unwrap();
    assert!(!empty.config.contains_key("channels"));
    assert!(empty.inputs.is_empty());
    assert!(empty.outputs.is_empty());
    assert!(
        engine
            .execute("@gemma/graphics#mix", &Values::new(), &Values::new())
            .unwrap()
            .is_empty()
    );
    {
        let mut compiled = engine.compile(&graph).unwrap();
        let mix = &compiled.interfaces()["blend"];
        assert!(!mix.config.contains_key("dimensions"));
        assert_eq!(
            mix.outputs["mean"],
            compiled.interfaces()["warm"].outputs["color"]
        );
        assert_eq!(
            compiled.run().unwrap()["blend"]["mean"],
            json!([0.5, 0, 0.5])
        );
    }
    graph
        .connections
        .push(serde_json::from_value(wire("cool", "color", "blend", "in2")).unwrap());
    let edited = engine.check(&graph).unwrap();
    assert_eq!(edited["blend"].variadic["in"].members.len(), 3);
    assert_eq!(edited["blend"].inputs["weights.in2"], Shape::Number);
    assert_eq!(
        engine.compile(&graph).unwrap().run().unwrap()["blend"]["mean"],
        json!([1. / 3., 0, 2. / 3.])
    );
    graph.nodes[1].config.insert("alpha".into(), json!(true));
    graph.nodes[1].config.insert("opacity".into(), json!(0.5));
    graph.connections.pop();
    {
        let mut compiled = engine.compile(&graph).unwrap();
        let result = compiled.run().unwrap();
        assert_eq!(result["blend"]["mean"], json!([1. / 3., 0, 2. / 3., 0.75]));
        assert_eq!(result["blend"]["mean.a"], 0.75);
    }
    engine
        .register(
            "pair",
            "export default { outputs: () => ({ color: vector(2) }) };",
        )
        .await
        .unwrap();
    graph.nodes[1].kind = "pair".into();
    graph.nodes[1].config.clear();
    let error = engine.check(&graph).unwrap_err();
    assert!(matches!(error, Error::Graph(GraphError::Mismatch { .. })));
    assert!(error.to_string().contains("warm.color"));
    assert!(error.to_string().contains("blend.in0"));
}

#[tokio::test]
async fn mix_weights_use_opacity_and_ignore_invisible_colors() {
    let (mut engine, _) = mixer();
    let config = Values::from([("weights".into(), json!({"in0":3, "in1":1}))]);
    for (left, right, expected) in [
        (
            json!([1, 0, 0, 0]),
            json!([0, 0, 1]),
            json!([0, 0, 1, 0.25]),
        ),
        (
            json!([1, 0, 0, 0]),
            json!([0, 1, 0, 0]),
            json!([0, 0, 0, 0]),
        ),
        (
            json!([1, 0, 0, 0.5]),
            json!([0, 0, 1, 0.5]),
            json!([0.75, 0, 0.25, 0.5]),
        ),
        (json!([1, 0, 0]), json!([0, 0, 1]), json!([0.75, 0, 0.25])),
    ] {
        let inputs = Values::from([("in0".into(), left), ("in1".into(), right)]);
        let result = engine
            .execute("@gemma/graphics#mix", &config, &inputs)
            .unwrap();
        assert_eq!(result["mean"], expected);
    }
}

#[tokio::test]
async fn variadic_groups_expand_only_real_wires_and_share_dimension_constraints() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          outputs: () => ({ rgb: vector(3), xy: vector(2), title: string() }),
          execute: () => ({ rgb: [1,2,3], xy: [4,5], title: "hello" })
        }"#,
        )
        .await
        .unwrap();
    engine.register("join", r#"
        const N = dimension();
        export default {
          inputs: () => ({ point: variadic(vector(N)), bias: number(), label: variadic(string()) }),
          outputs: ({ shapes }) => ({ first: vector(N), keys: array(string(), Object.keys(shapes).length) }),
          execute: ({ inputs }) => ({ first: inputs.point2 ?? null, keys: Object.keys(inputs) })
        }"#).await.unwrap();
    let mut g = graph(json!({
        "nodes":[{"id":"s","kind":"source"},{"id":"j","kind":"join"}],
        "connections":[wire("s","rgb","j","point11"), wire("s","title","j","label0"), wire("s","rgb","j","point2")]
    }));
    {
        let mut compiled = engine.compile(&g).unwrap();
        let spec = &compiled.interfaces()["j"];
        assert_eq!(spec.variadic["point"].members, ["point2", "point11"]);
        assert_eq!(
            spec.outputs["first"],
            compiled.interfaces()["s"].outputs["rgb"]
        );
        let result = compiled.run().unwrap();
        assert_eq!(
            result["j"]["keys"],
            json!(["point2", "point11", "bias", "label0"])
        );
        assert_eq!(result["j"]["first"], json!([1, 2, 3]));
    }
    g.connections[0].from.port = "xy".into();
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    for malformed in ["point", "point01", "point-1", "point4294967296"] {
        g.connections[0].to.port = malformed.into();
        assert!(matches!(
            engine.check(&g),
            Err(Error::Graph(GraphError::UnknownInput(_)))
        ));
    }
}

#[tokio::test]
async fn pinned_inputs_round_trip_per_group_and_supply_null_until_connected() {
    use gemma::PinnedInput::{Connected, Open};
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "pair",
            r#"
        export default {
          inputs: () => ({ left: variadic(number()), right: variadic(number()), right01: number() }),
          outputs: () => ({ out: number() }),
          execute: ({ inputs }) => ({ out: Object.values(inputs).filter(x => x === null).length })
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "nodes":[{"id":"a","kind":"pair"},
                 {"id":"b","kind":"pair","pinned_inputs":["right2","left10","left3"]}],
        "connections":[wire("a","out","b","left3"),wire("a","out","b","right1")]
    }));
    let saved = serde_json::to_value(&g).unwrap();
    assert!(saved["nodes"][0].get("pinned_inputs").is_none());
    let mut restored = graph(saved);
    {
        let mut compiled = engine.compile(&restored).unwrap();
        let b = &compiled.interfaces()["b"];
        assert_eq!(b.variadic["left"].members, ["left3", "left10"]);
        assert_eq!(b.variadic["left"].pinned.len(), 2);
        assert_eq!(b.variadic["right"].pinned.len(), 1);
        assert_eq!(b.pinned_input("left3"), Some(Connected));
        assert_eq!(b.pinned_input("left10"), Some(Open));
        assert_eq!(b.pinned_input("right1"), None);
        assert_eq!(compiled.run().unwrap()["b"]["out"], 3);
    }
    for invalid in ["fixed", "left", "right01", "gone2"] {
        restored.nodes[1].pinned_inputs = [invalid.to_string()].into();
        assert!(matches!(
            engine.check(&restored),
            Err(Error::Graph(GraphError::InvalidPin(_)))
        ));
    }
}

#[tokio::test]
async fn variadic_declarations_reject_ambiguous_ports_and_settings() {
    let mut engine = Engine::new().unwrap();
    for (index, inputs) in [
        "x: variadic(number()), x0: string()",
        "x1: variadic(number())",
        "x: variadic(number(), {weights:'missing'})",
        "x: variadic(number(), {weights:'w'}), y: variadic(number(), {weights:'w'})",
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("ambiguous{index}");
        engine
            .register(
                &kind,
                format!("export default {{ config: {{w:{{}}}}, inputs: () => ({{ {inputs} }}) }}"),
            )
            .await
            .unwrap();
        let err = engine
            .resolve(&kind, &Values::new())
            .unwrap_err()
            .to_string();
        assert!(err.contains("inputs."), "{err}");
    }
}

#[tokio::test]
async fn config_is_static_and_validated_before_callbacks() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "split",
            r#"
        const config = {
          enabled: true, count: 2, label: "name", mode: "xy"
        };
        export default {
          config,
          validate({ config: c }) {
            if (typeof c.enabled !== "boolean") throw Error("config.enabled");
            if (!Number.isInteger(c.count) || c.count < 0 || c.count > 5) throw Error("config.count");
            if (typeof c.label !== "string") throw Error("config.label");
            if (!["xy", "xyz"].includes(c.mode)) throw Error("config.mode");
          },
          inputs({ config: c }) {
            config.count = 99;
            if (!Object.isFrozen(c)) throw Error("mutable");
            if (c.enabled) throw Error("deliberate");
            return {};
          },
          outputs: ({ config: c }) => Object.fromEntries(Array.from({length:c.count}, (_,i) =>
            [c.label+i, {length:c.mode.length, items:"number"}])),
          execute: () => ({})
        }"#,
        )
        .await
        .unwrap();
    assert_eq!(engine.config("split").unwrap().len(), 4);
    for (name, value) in [
        ("count", json!(-1)),
        ("count", json!(1.5)),
        ("count", json!(6)),
        ("enabled", json!(1)),
        ("label", json!(false)),
        ("mode", json!("rgb")),
        ("other", json!(0)),
    ] {
        let err = engine
            .resolve("split", &Values::from([(name.into(), value)]))
            .unwrap_err()
            .to_string();
        assert!(err.contains(&format!("config.{name}")), "{err}");
    }
    for count in [0, 1, 4] {
        let ports = engine
            .resolve(
                "split",
                &Values::from([
                    ("enabled".into(), json!(false)),
                    ("count".into(), json!(count)),
                    ("mode".into(), json!("xyz")),
                ]),
            )
            .unwrap();
        assert_eq!(ports.outputs.len(), count);
        if count > 0 {
            assert_eq!(
                ports.outputs["name0"],
                Shape::Array {
                    length: ArrayLength::Fixed(3),
                    items: Box::new(Shape::Number),
                    vector: false,
                    name: None,
                }
            );
        }
    }
    let ports = engine
        .resolve("split", &Values::from([("enabled".into(), json!(false))]))
        .unwrap();
    assert_eq!(ports.outputs.len(), 2);
}

#[tokio::test]
async fn rejects_malformed_definitions_and_shapes() {
    let mut engine = Engine::new().unwrap();
    for source in [
        "export default {",
        "export default {inputs: null}",
        "export default {config(){}, inputs(){}, outputs(){}, execute(){}}",
        "export default {get config(){return {}}, inputs(){}, outputs(){}, execute(){}}",
        "export default {execute: 1}",
        "export default {config:{x:{type:'number',default:NaN}}, inputs(){}, outputs(){}, execute(){}}",
        "export default {config:{x:1}, validate: false, inputs(){}, outputs(){}, execute(){}}",
        "export default {config:{}, display: {}, inputs(){}, outputs(){}, execute(){}}",
    ] {
        assert!(
            matches!(
                engine.register("bad", source).await,
                Err(Error::Definition { .. })
            ),
            "{source}"
        );
        assert!(engine.config("bad").is_none());
    }
    for (i, shape) in [
        "'bogus'",
        "undefined",
        "{length:-1,items:'number'}",
        "{length:'3',items:'number'}",
        "{length:'*',items:'bogus'}",
        "{fields:{p:42}}",
        "{items:'number'}",
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("malformed{i}");
        engine.register(&kind,format!("export default {{config:{{}}, inputs:()=>({{}}), outputs:()=>({{p:{shape}}}), execute(){{}}}}")).await.unwrap();
        let err = engine.check(&single(&kind)).unwrap_err().to_string();
        assert!(err.contains("outputs.p"), "{err}");
    }
    assert!(matches!(
        engine.register("malformed0", "").await,
        Err(Error::InvalidKind(_))
    ));
}

#[tokio::test]
async fn topology_errors_are_reported_without_execution() {
    let mut engine = Engine::new().unwrap();
    engine.register("pass", "export default {config:{}, inputs:()=>({i:'string'}), outputs:()=>({o:'string'}), execute(){throw Error('must not run')}}").await.unwrap();
    let check = |engine: &mut Engine, connections: Vec<Value>| {
        let g = graph(
            json!({"nodes":[{"id":"x","kind":"pass"},{"id":"y","kind":"pass"}],"connections":connections}),
        );
        engine.check(&g)
    };
    let xy = wire("x", "o", "y", "i");
    check(&mut engine, vec![xy.clone()]).unwrap();
    assert!(matches!(
        check(&mut engine, vec![xy.clone(), xy.clone()]),
        Err(Error::Graph(GraphError::DuplicateInput(_)))
    ));
    for cycle in [
        vec![xy, wire("y", "o", "x", "i")],
        vec![wire("x", "o", "x", "i")],
    ] {
        assert!(matches!(
            check(&mut engine, cycle),
            Err(Error::Graph(GraphError::InstantFeedback(_)))
        ));
    }
    assert!(matches!(
        check(&mut engine, vec![wire("x", "o", "z", "i")]),
        Err(Error::Graph(GraphError::UnknownNode(_)))
    ));
    assert!(matches!(
        check(&mut engine, vec![wire("x", "no", "y", "i")]),
        Err(Error::Graph(GraphError::UnknownOutput(_)))
    ));
    assert!(matches!(
        check(&mut engine, vec![wire("x", "o", "y", "no")]),
        Err(Error::Graph(GraphError::UnknownInput(_)))
    ));
    let mut g = single("pass");
    g.nodes.push(g.nodes[0].clone());
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::DuplicateId(_)))
    ));
    assert!(matches!(
        engine.check(&single("missing")),
        Err(Error::Resolve { .. })
    ));
    assert!(
        engine
            .compile(&Graph::default())
            .unwrap()
            .run()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn shared_outputs_are_immutable_and_ports_resolve_once_per_plan() {
    let mut engine = Engine::new().unwrap();
    engine.register("source", r#"
        let runs = 0, resolutions = 0;
        export default {
          config:{}, inputs:()=>({}),
          outputs() {
            if (++resolutions !== 1) throw Error("resolved again");
            return {frame:{fields:{active:"boolean",pixels:{length:1,items:{length:2,items:"number"}}}}};
          },
          execute:()=>({frame:{active:true,pixels:[[++runs,2]]}})
        }"#).await.unwrap();
    engine
        .register(
            "sink",
            r#"
        const shape = {fields:{pixels:{length:1,items:{length:2,items:"number"}},active:"boolean"}};
        export default {
          config:{}, inputs:()=>({a:shape,b:shape}), outputs:()=>({}),
          execute({ inputs: {a,b} }) {
            if (!Object.isFrozen(a.pixels[0]) || a !== b || !b.active) throw Error("bad input");
            return {};
          }
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "nodes":[{"id":"left","kind":"sink"},{"id":"right","kind":"sink"},{"id":"s","kind":"source"}],
        "connections":[wire("s","frame","left","a"),wire("s","frame","left","b"),
                       wire("s","frame","right","a"),wire("s","frame","right","b")]
    }));
    let mut plan = engine.compile(&g).unwrap();
    for n in 1..=3 {
        let results = plan.run().unwrap();
        assert_eq!(results["s"]["frame"]["pixels"], json!([[n, 2]]));
        assert!(results["left"].is_empty() && results["right"].is_empty());
    }
}

#[tokio::test]
async fn checks_every_output_on_every_run_before_forwarding() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        let tick = 0;
        export default {
          config:{}, inputs:()=>({}),
          outputs:()=>({x:"number", unused:{fields:{position:{length:2,items:"number"}}}}),
          execute:()=>({x:++tick, unused:{position:[0,tick === 2 ? "oops" : 1]}})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "count",
            r#"
        let count = 0;
        export default {
          config:{}, inputs:()=>({x:"number"}), outputs:()=>({count:"number"}),
          execute:()=>({count:++count})
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "nodes":[{"id":"producer","kind":"source"},{"id":"consumer","kind":"count"}],
        "connections":[wire("producer","x","consumer","x")]
    }));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["consumer"]["count"], 1);
    let err = plan.run().unwrap_err().to_string();
    assert!(
        err.contains("producer.outputs.unused.position[1]: expected number"),
        "{err}"
    );
    assert_eq!(plan.run().unwrap()["consumer"]["count"], 2);
}

#[tokio::test]
async fn rejects_missing_extra_and_non_json_outputs_even_without_wires() {
    let mut engine = Engine::new().unwrap();
    for (i, (result, message)) in [
        ("{}", "missing p"),
        ("{p:[1], extra:undefined}", "unexpected extra"),
        ("{p:[null]}", "expected number"),
        ("{p:[1,2]}", "expected length 1"),
        ("{p:Array(1)}", "missing array item"),
        ("{p:[NaN]}", "expected number"),
        ("{p:[Infinity]}", "expected number"),
        ("{p:[undefined]}", "expected number"),
        ("Promise.resolve({p:[1]})", "expected a plain object"),
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("bad{i}");
        engine
            .register(
                &kind,
                format!(
                    r#"
            export default {{
              config: {{}}, inputs:()=>({{}}),
              outputs:()=>({{p:{{length:1,items:"number"}}}}),
              execute:()=>({result})
            }}"#
                ),
            )
            .await
            .unwrap();
        let err = engine
            .compile(&single(&kind))
            .unwrap()
            .run()
            .unwrap_err()
            .to_string();
        assert!(err.contains("n.outputs") && err.contains(message), "{err}");
    }
}

#[tokio::test]
async fn zero_ports_still_executes_and_reports_exceptions() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "empty",
            r#"
        export default {
          config:{}, inputs:()=>({}), outputs:()=>({}),
          execute(){ throw Error("render failed"); }
        }"#,
        )
        .await
        .unwrap();
    let err = engine
        .compile(&single("empty"))
        .unwrap()
        .run()
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("n: execute threw Error: render failed"),
        "{err}"
    );
}

#[tokio::test]
async fn individual_nodes_trust_inputs_and_check_outputs() {
    let (mut engine, _) = mixer();
    let config = Values::new();
    let mut inputs = Values::from([
        ("in0".into(), json!([0, 1, 0])),
        ("in1".into(), json!([1, 1, 0])),
    ]);
    assert_eq!(
        engine
            .execute("@gemma/graphics#mix", &config, &inputs)
            .unwrap()["mean"],
        json!([0.5, 1, 0])
    );
    inputs.insert("in1".into(), json!([0, "wrong", 0]));
    let error = engine
        .execute("@gemma/graphics#mix", &config, &inputs)
        .unwrap_err()
        .to_string();
    assert!(error.contains("mix.outputs.mean[1]"), "{error}");
    engine
        .register(
            "wrong",
            r#"
        export default {
          config: {}, inputs: () => ({}), outputs: () => ({tag:"string"}),
          execute: () => ({tag:true})
        }"#,
        )
        .await
        .unwrap();
    let error = engine
        .execute("wrong", &Values::new(), &Values::new())
        .unwrap_err()
        .to_string();
    assert!(error.contains("wrong.outputs.tag"), "{error}");
}

#[tokio::test]
async fn ports_keep_declaration_order_independent_of_connection_order() {
    let (mut engine, mut graph) = mixer();
    let mut many = graph.clone();
    many.connections = (0..12)
        .rev()
        .map(|i| serde_json::from_value(wire("cool", "color", "blend", &format!("in{i}"))).unwrap())
        .collect();
    let checked = engine.check(&many).unwrap();
    let expected: Vec<_> = (0..12).map(|i| format!("in{i}")).collect();
    let weights = expected.iter().map(|name| format!("weights.{name}"));
    assert!(
        checked["blend"]
            .inputs
            .keys()
            .cloned()
            .eq(expected.iter().cloned().chain(weights))
    );

    engine.register("ordered", r#"
        const color = {length:3, items:"number"};
        export default {
          config:{z:"z", a:"a"},
          inputs:()=>({second:color, first:color}),
          outputs:()=>({order:"string"}),
          execute:({ inputs, config })=>({order:Object.keys(inputs).concat(Object.keys(config)).join(",")})
        }"#).await.unwrap();
    graph.nodes[0].kind = "ordered".into();
    graph.nodes[0].config.clear();
    graph.connections[0].to.port = "first".into();
    graph.connections[1].to.port = "second".into();
    let mut plan = engine.compile(&graph).unwrap();
    assert_eq!(plan.run().unwrap()["blend"]["order"], "second,first,z,a");
}

#[tokio::test]
async fn variable_vectors_change_length_without_recompiling() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        const frames = [[], [1, 2, 3], [4], [5, "oops"], Array(1)];
        export default {
          config: {},
          inputs: () => ({}),
          outputs: () => ({ samples: vector() }),
          execute: () => ({ samples: frames.shift() })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "double",
            r#"
        const vector = { length: "*", items: "number" };
        export default {
          config: {},
          inputs: () => ({ samples: vector }),
          outputs: () => ({ result: vector }),
          execute: ({ inputs: { samples } }) => ({ result: samples.map(x => x * 2) })
        }"#,
        )
        .await
        .unwrap();

    let bad = Values::from([("samples".into(), json!([1, false]))]);
    assert_eq!(
        engine.execute("double", &Values::new(), &bad).unwrap()["result"],
        json!([2, 0])
    );

    let g = graph(json!({
        "nodes": [{"id":"a","kind":"source"}, {"id":"b","kind":"double"}],
        "connections": [wire("a","samples","b","samples")]
    }));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(
        plan.interfaces()["a"].outputs["samples"],
        Shape::Array {
            length: ArrayLength::Any,
            items: Box::new(Shape::Number),
            vector: true,
            name: None,
        }
    );
    for expected in [json!([]), json!([2, 4, 6]), json!([8])] {
        assert_eq!(plan.run().unwrap()["b"]["result"], expected);
    }
    for message in [
        "a.outputs.samples[1]: expected number",
        "a.outputs.samples[0]: missing array item",
    ] {
        let err = plan.run().unwrap_err().to_string();
        assert!(err.contains(message), "{err}");
    }
}

#[tokio::test]
async fn vector_connections_check_length_direction_and_nested_item_shapes() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "points",
            r#"
        const shape = ({ variable, dimensions }) => ({
          fields: { points: {
            length: variable ? "*" : 2,
            items: { length: dimensions, items: "number" }
          } }
        });
        export default {
          config: {
            variable: false,
            dimensions: 2
          },
          inputs: () => ({}),
          outputs: ({ config: c }) => ({ data: shape(c) }),
          execute: () => ({ data: {points: [[1, 2], [3, 4]]} })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "count",
            r#"
        export default {
          config: { variable: true },
          inputs: ({ config: { variable } }) => ({
            data: { fields: { points: {
              length: variable ? "*" : 2, items: { length: 2, items: "number" }
            } } }
          }),
          outputs: () => ({ count: "number" }),
          execute: ({ inputs: { data } }) => ({ count: data.points.length })
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "nodes": [{"id":"a","kind":"points"}, {"id":"b","kind":"count"}],
        "connections": [wire("a","data","b","data")]
    }));
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["b"]["count"], 2);
    g.nodes[0].config.insert("dimensions".into(), json!(3));
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    g.nodes[0].config = Values::from([("variable".into(), json!(true))]);
    g.nodes[1].config.insert("variable".into(), json!(false));
    assert!(matches!(
        engine.compile(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
}

#[tokio::test]
async fn input_shapes_propagate_through_a_graph_before_execution() {
    let (mut engine, _) = mixer();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    engine
        .register(
            "pass",
            r#"
        export default {
          config: {},
          inputs: () => ({ x: { length: "*", items: "number" } }),
          outputs({ shapes: { x } }) {
            if (!Object.isFrozen(x)) throw Error("mutable input shape");
            return { y: x };
          },
          execute: ({ inputs: { x } }) => ({ y: x })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"
        export default {
          config: {},
          inputs: () => ({ x: { length: 6, items: "number" } }),
          outputs: () => ({}),
          execute: () => ({})
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "nodes": [
            {"id":"end","kind":"sink"}, {"id":"r","kind":"repeat"},
            {"id":"p","kind":"pass"}, {"id":"c","kind":"@gemma/graphics#color","config":{"color":[1,0,0]}}
        ],
        "connections": [
            wire("p","y","r","samples")
        ]
    }));
    let open = engine.check(&g).unwrap();
    assert_eq!(open["r"].outputs["repeated"], open["p"].inputs["x"]);
    g.connections
        .push(serde_json::from_value(wire("c", "color", "p", "x")).unwrap());
    g.connections
        .push(serde_json::from_value(wire("r", "repeated", "end", "x")).unwrap());
    let checked = engine.check(&g).unwrap();
    assert_eq!(checked["p"].inputs["x"], open["p"].inputs["x"]);
    assert_eq!(checked["p"].outputs["y"], checked["c"].outputs["color"]);
    assert_eq!(checked["r"].outputs["repeated"], checked["end"].inputs["x"]);
    {
        let mut plan = engine.compile(&g).unwrap();
        assert_eq!(plan.interfaces(), &checked);
        assert_eq!(
            plan.run().unwrap()["r"]["repeated"],
            json!([1, 1, 0, 0, 0, 0])
        );
    }
    g.nodes[1].config.insert("copies".into(), json!(3));
    assert!(
        matches!(engine.check(&g), Err(Error::Graph(GraphError::Mismatch{from,to,..}))
        if from.to_string() == "r.repeated" && to.to_string() == "end.x")
    );
}

#[tokio::test]
async fn a_still_node_runs_again_after_an_error_that_can_pass() {
    let mut engine = Engine::new().unwrap();
    let source = "let tries = 0;
        export default { outputs: { tries: number() }, execute() {
            const { card } = globalThis[Symbol.for('gemma.media')];
            if (!tries++) throw card.trouble('late');
            return { tries };
        } };";
    engine.register("shy", source).await.unwrap();
    let mut live = engine.live(&single("shy")).unwrap();
    live.refresh(&["n".into()]).unwrap();
    assert!(live.errors()["n"].contains("still at work"));
    live.advance_to(std::time::Duration::from_secs(1), 120)
        .unwrap();
    live.refresh(&["n".into()]).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["n"]["tries"], 2);
}

#[tokio::test]
async fn every_picture_fits_every_picture_port_and_reads_in_every_format() {
    let mut engine = Engine::new().unwrap();
    let make = "export default {
        outputs: { list: array(texture()) },
        execute: () => ({ list: Object.entries({ rgba8: [255, 128, 0, 51], rgba16f: [2, 0.25, -1, 1], r8: [51], r32f: [0.25] })
            .map(([format, samples]) => createTexture({ width: 1, height: 1, format }, samples)) }),
    }";
    let read = "const show = image => ['rgba8', 'rgba16f', 'r8', 'r32f']
        .map(format => Array.from(readBuffer(image, format), n => Math.round(1000 * n) / 1000).join()).join(' ');
    export default {
        pixels: true, inputs: { image: texture() }, outputs: { text: string() },
        execute: ({ inputs: { image } }) => ({ text: show(image) }),
        display: ({ ports: { image } }) => [ui.text(['rgba8', 'r8'].map(format => glance(image.value, format).data.join()).join(' '))],
    }";
    engine.register("make", make).await.unwrap();
    engine.register("read", read).await.unwrap();
    let mut live = engine
        .live(&graph(json!({
            "nodes": [{"id":"make","kind":"make"},{"id":"read","kind":"read"}],
            "connections": [wire("make", "list", "read", "image")],
        })))
        .unwrap();
    live.step().unwrap();
    live.refresh(&["read".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(
        live.results()["read"]["text"],
        json!([
            "255,128,0,51 1,0.502,0,0.2 29 0.114",
            "255,64,0,255 2,0.25,-1,1 136 0.532",
            "51,51,51,255 0.2,0.2,0.2,1 51 0.2",
            "64,64,64,255 0.25,0.25,0.25,1 64 0.25",
        ])
    );
    let frame = live.present(&["read".into()], None).unwrap();
    let card = frame.displays["read"].to_string();
    assert!(card.contains("255,128,0,51 29"), "{card}");
}

#[tokio::test]
async fn runtime_lengths_refine_output_checks_for_graphs_and_single_nodes() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        const frames = [[], [1,2,3], [4]];
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({ x: { length: "*", items: "number" } }),
          execute: () => ({ x: frames.shift() })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    engine
        .register(
            "bad",
            r#"
        export default {
          config: {},
          inputs: () => ({ x: { length: "*", items: "number" } }),
          outputs: ({ shapes: { x } }) => ({ y: x }),
          execute: () => ({ y: [] })
        }"#,
        )
        .await
        .unwrap();

    let inputs = Values::from([("x".to_owned(), json!([1, 2, 3]))]);
    let err = engine
        .execute("bad", &Values::new(), &inputs)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("bad.outputs.y: expected length 3, got 0"),
        "{err}"
    );

    let g = graph(json!({
        "nodes": [{"id":"s","kind":"source"},{"id":"r","kind":"repeat"},{"id":"b","kind":"bad"}],
        "connections": [wire("s","x","r","samples"),wire("r","repeated","b","x")]
    }));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["b"]["y"], json!([]));
    for length in [6, 2] {
        let err = plan.run().unwrap_err().to_string();
        assert!(
            err.contains(&format!("b.outputs.y: expected length {length}, got 0")),
            "{err}"
        );
    }
}

#[tokio::test]
async fn outputs_are_declared_again_only_when_a_shape_can_have_changed() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "clock",
            "export default {
                outputs: { tick: number(), half: number() },
                execute: () => ({ tick: performance.now(), half: Math.floor(performance.now() / 2) }),
            }",
        ),
        (
            "list",
            "export default {
                inputs: { half: number() }, outputs: { list: vector() },
                execute: ({ inputs: { half } }) => ({ list: Array(1 + half).fill(1) }),
            }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    for (kind, outputs) in [
        ("plain", "() => ({ y: vector(), calls: called() })"),
        (
            "shaped",
            "({ shapes: { x } }) => ({ y: x, calls: called() })",
        ),
    ] {
        let source = format!(
            "let calls = 0;
            const called = () => {{ calls++; return number(); }};
            export default {{
                inputs: {{ x: vector(), tick: number() }}, outputs: {outputs},
                execute: ({{ inputs: {{ x }} }}) => ({{ y: x.length === 4 ? [1, 1, 1, 'no'] : x, calls }}),
            }}"
        );
        engine.register(kind, source).await.unwrap();
    }
    for (kind, more) in [("plain", [0., 0., 0., 0.]), ("shaped", [0., 1., 1., 2.])] {
        let g = graph(json!({
            "simulation_hz": 1000,
            "nodes": [{"id":"c","kind":"clock"}, {"id":"l","kind":"list"}, {"id":"n","kind":kind}],
            "connections": [wire("c","half","l","half"), wire("c","tick","n","tick"), wire("l","list","n","x")]
        }));
        let mut plan = engine.compile(&g).unwrap();
        let mut run = |tick| plan.run_at(std::time::Duration::from_millis(tick));
        let mut calls = |tick| run(tick).unwrap()["n"]["calls"].as_f64().unwrap();
        let first = calls(0);
        assert_eq!([1, 2, 3, 4].map(|tick| calls(tick) - first), more, "{kind}");
        let error = run(6).unwrap_err().to_string();
        assert!(error.contains("n.outputs.y[3]: expected number"), "{error}");
        assert_eq!(run(8).unwrap()["n"]["y"], json!([1, 1, 1, 1, 1]), "{kind}");
    }
}

#[tokio::test]
async fn a_named_length_follows_the_values_of_every_tick() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default {
                outputs: { x: union(vector(2), vector(3)) },
                execute: () => ({ x: Array(2 + performance.now() % 2).fill(1) }),
            }",
        ),
        (
            "same-length",
            "const N = dimension();
            export default {
                inputs: { x: union(string(), vector(N)) }, outputs: { y: vector(N) },
                execute: ({ inputs: { x } }) => ({ y: performance.now() < 4 ? x : [1, 1] }),
            }",
        ),
        (
            "pair",
            "const N = dimension();
            export default {
                outputs: { a: vector(N), b: vector(N) },
                execute() {
                    const a = Array(1 + performance.now()).fill(1);
                    return { a, b: performance.now() < 3 ? a : [1] };
                },
            }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let g = graph(json!({
        "nodes": [{"id":"s","kind":"source"}, {"id":"n","kind":"same-length"}],
        "connections": [wire("s","x","n","x")]
    }));
    for (mut g, port, last, message) in [
        (g, "y", 4, "expected length 3, got 2"),
        (single("pair"), "b", 2, "expected length 4, got 1"),
    ] {
        g.simulation_hz = 1000;
        let mut plan = engine.compile(&g).unwrap();
        let mut run = |tick| plan.run_at(std::time::Duration::from_millis(tick));
        for tick in 0..=last {
            let length = if port == "y" { 2 + tick % 2 } else { 1 + tick };
            let expected = json!(vec![1; length as usize]);
            assert_eq!(run(tick).unwrap()["n"][port], expected);
        }
        let error = run(last + 1).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn a_checked_value_passes_through_a_node_without_a_copy() {
    let mut engine = Engine::new().unwrap();
    let list = "const list = id => array(struct({ id, at: vector(2) }));";
    for (kind, source) in [
        (
            "source",
            "export default {
                outputs: { list: list(string()) },
                execute: () => ({ list: [{ id: 'a', at: [1, 2] }, { id: 'b', at: [3, 4] }] }),
            }",
        ),
        (
            "pass",
            "const edits = {
                none: list => list,
                turned: ([a, b]) => [b, a],
                id: list => [...list, { id: 3, at: [5, 6] }],
                length: ([a, b]) => [a, { ...b, at: [...b.at, 0] }],
                missing: ([a]) => [a, { id: 'b' }],
                narrow: list => list,
            };
            export default {
                config: { edit: 'none' },
                inputs: { list: list(string()) },
                outputs: ({ config }) => ({ list: list(config.edit === 'narrow' ? literal('a') : string()) }),
                execute: ({ config, inputs }) => ({ list: edits[config.edit](inputs.list) }),
            }",
        ),
        (
            "compare",
            "export default {
                inputs: { a: list(string()), b: list(string()) },
                outputs: { list: boolean(), items: boolean(), frozen: boolean() },
                execute: ({ inputs: { a, b } }) => ({
                    list: a === b, items: b.every(item => a.includes(item)),
                    frozen: [b, b[0], b[0].at].every(Object.isFrozen),
                }),
            }",
        ),
    ] {
        let source = format!("{list}\n{source}");
        engine.register(kind, source).await.unwrap();
    }
    let mut run = |edit: &str| {
        let g = graph(json!({
            "nodes": [{"id":"s","kind":"source"}, {"id":"p","kind":"pass","config":{"edit":edit}},
                      {"id":"c","kind":"compare"}],
            "connections": [wire("s","list","p","list"), wire("s","list","c","a"), wire("p","list","c","b")]
        }));
        engine.compile(&g)?.run()
    };
    for (edit, same) in [("none", true), ("turned", false)] {
        assert_eq!(
            json!(run(edit).unwrap()["c"]),
            json!({"list": same, "items": true, "frozen": true})
        );
    }
    for (edit, message) in [
        ("id", "p.outputs.list[2].id: expected string, got 3"),
        ("length", "p.outputs.list[1].at: expected length 2, got 3"),
        ("missing", "p.outputs.list[1]: missing at"),
        ("narrow", "p.outputs.list[1].id: expected literal \"a\""),
    ] {
        let error = run(edit).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn a_long_list_of_scalars_is_checked_once_and_still_has_to_fit() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default {
                outputs: { list: vector() },
                execute: () => ({ list: Array.from({ length: 1000 }, (_, i) => i) }),
            }",
        ),
        (
            "pass",
            "class List extends Array {}
            const edits = {
                none: list => list,
                equal: list => [...list],
                longer: list => [...list, 1],
                text: list => list.with(700, '700'),
                infinite: list => list.with(999, Infinity),
                undefined: list => list.with(999, undefined),
                subclass: list => List.from(list),
                words: list => list,
                write: list => { list[0] = 1; return list; },
            };
            export default {
                config: { edit: 'none', length: 0 },
                inputs: { list: vector() },
                outputs: ({ config }) => ({ list: array(config.edit === 'words' ? string() : number(), config.length || '*') }),
                execute: ({ config, inputs }) => ({ list: edits[config.edit](inputs.list) }),
            }",
        ),
        (
            "compare",
            "export default {
                inputs: { a: vector(), b: any() },
                outputs: { same: boolean(), equal: boolean() },
                execute: ({ inputs: { a, b } }) => ({
                    same: a === b, equal: a.length === b.length && a.every((n, i) => n === b[i]),
                }),
            }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let mut run = |edit: &str, length: u32| {
        let g = graph(json!({
            "nodes": [{"id":"s","kind":"source"}, {"id":"c","kind":"compare"},
                      {"id":"p","kind":"pass","config":{"edit":edit,"length":length}}],
            "connections": [wire("s","list","p","list"), wire("s","list","c","a"), wire("p","list","c","b")]
        }));
        engine.compile(&g)?.run()
    };
    for (edit, length, same) in [
        ("none", 0, true),
        ("none", 1000, true),
        ("equal", 1000, false),
        ("subclass", 1000, false),
    ] {
        assert_eq!(
            json!(run(edit, length).unwrap()["c"]),
            json!({"same": same, "equal": true})
        );
    }
    for (edit, length, message) in [
        ("none", 999, "list: expected length 999, got 1000"),
        ("longer", 1000, "list: expected length 1000, got 1001"),
        ("text", 0, "list[700]: expected number, got string"),
        ("infinite", 0, "list[999]: expected number, got Infinity"),
        ("undefined", 0, "list[999]: expected number, got undefined"),
        ("words", 0, "list[0]: expected string, got 0"),
        ("write", 0, "a node must not change a list that it gets"),
    ] {
        let error = run(edit, length).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[tokio::test]
async fn a_list_must_not_miss_an_item() {
    let mut engine = Engine::new().unwrap();
    let source = "export default {
            config: { length: 0, tuple: false },
            outputs: ({ config: { length, tuple: fixed } }) =>
                ({ list: fixed ? tuple(...Array(length).fill(number())) : vector() }),
            execute({ config: { length } }) {
                const list = Array.from({ length }, (_, i) => i);
                delete list[2];
                return { list };
            },
        }";
    engine.register("source", source).await.unwrap();
    for (length, tuple) in [(3, false), (3, true), (1000, false)] {
        let config = json!({"length": length, "tuple": tuple});
        let g = graph(json!({"nodes": [{"id":"s","kind":"source","config":config}]}));
        let error = engine.compile(&g).unwrap().run().unwrap_err().to_string();
        assert!(
            error.contains("list[2]: missing array item"),
            "{config}: {error}"
        );
    }
}

#[tokio::test]
async fn a_shared_value_has_its_own_place_in_every_union() {
    let mut engine = Engine::new().unwrap();
    let shapes = "const points = struct({ points: array(vector(2)) });
        const names = struct({ names: array(string()) });";
    for (kind, source) in [
        (
            "source",
            "export default {
                outputs: { x: points },
                execute: () => ({ x: { points: [[1, 2], [3, 4], [5, 6]] } }),
            }",
        ),
        (
            "split",
            "export default {
                inputs: { x: points },
                outputs: { a: union(points, names), b: union(names, points) },
                execute: ({ inputs: { x } }) => ({ a: x, b: x }),
            }",
        ),
        (
            "lengths",
            "const same = (shape, member) => array(number(), shape.union[member].fields.points.length);
            export default {
                config: { a: 3, b: 3 },
                inputs: { a: union(points, names), b: union(points, names) },
                outputs: ({ shapes: { a, b } }) => ({ a: same(a, 0), b: same(b, 1) }),
                execute: ({ config }) => ({ a: Array(config.a).fill(0), b: Array(config.b).fill(0) }),
            }",
        ),
    ] {
        let source = format!("{shapes}\n{source}");
        engine.register(kind, source).await.unwrap();
    }
    let mut run = |a, b| {
        let g = graph(json!({
            "nodes": [{"id":"s","kind":"source"}, {"id":"p","kind":"split"},
                      {"id":"n","kind":"lengths","config":{"a":a,"b":b}}],
            "connections": [wire("s","x","p","x"), wire("p","a","n","a"), wire("p","b","n","b")]
        }));
        engine.compile(&g)?.run()
    };
    run(3, 3).unwrap();
    for (a, b, port) in [(1, 3, "a"), (3, 1, "b")] {
        let error = run(a, b).unwrap_err().to_string();
        let message = format!("n.outputs.{port}: expected length 3, got 1");
        assert!(error.contains(&message), "{error}");
    }
}

#[tokio::test]
async fn components_that_a_sample_reveals_stay_in_their_vector() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        const frames = [[1,2], [3], null, [4,5,6]];
        export default {
          config: {fixed:false}, outputs: ({config}) => ({ x: config.fixed ? vector(2) : vector() }),
          execute: ({config}) => ({ x: config.fixed ? [7,8] : frames.shift() })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "each",
            r#"
        export default {
          inputs: { x: vector() },
          outputs: ({ shapes: { x } }) => ({
            y: x.length === "*" ? vector() : components(...Array.from({length:x.length}, (_, i) => String(i))),
          }),
          execute: ({ inputs: { x } }) => ({ y: x })
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "nodes": [{"id":"s","kind":"source"},{"id":"e","kind":"each"}],
        "connections": [wire("s","x","e","x")]
    }));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.interfaces()["e"].outputs.len(), 1);
    for expected in [json!([1, 2]), json!([3]), Value::Null, json!([4, 5, 6])] {
        assert_eq!(plan.run().unwrap()["e"]["y"], expected);
    }
    drop(plan);
    g.nodes[0].config.insert("fixed".into(), json!(true));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.interfaces()["e"].outputs.len(), 3);
    assert_eq!(plan.run().unwrap()["e"]["y"], json!([7, 8]));
}

#[tokio::test]
async fn runtime_declarations_cannot_break_compiled_connections() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({ x: { length: "*", items: "number" } }),
          execute: () => ({ x: [0,1] })
        }"#,
        )
        .await
        .unwrap();
    engine.register("contradiction", r#"
        export default {
          config: {}, inputs: () => ({ x: { length: "*", items: "number" } }),
          outputs: ({ shapes: { x } }) => ({ y: { length: x.length === "*" ? 3 : x.length, items:"number" } }),
          execute: ({ inputs: { x } }) => ({ y: x })
        }"#).await.unwrap();
    let g = graph(json!({
        "nodes": [{"id":"s","kind":"source"},{"id":"b","kind":"contradiction"}],
        "connections": [wire("s","x","b","x")]
    }));
    let err = engine.compile(&g).unwrap().run().unwrap_err().to_string();
    assert!(err.contains("b.outputs.y: output shape conflicts"), "{err}");
}

#[tokio::test]
async fn nested_lengths_are_concrete_only_when_rows_agree() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "rows",
            r#"
        const row = { length: "*", items: "number" };
        export default {
          config: {},
          inputs: () => ({ data: { fields: { rows: { length: "*", items: row } } } }),
          outputs: ({ shapes: { data } }) => ({ sample: data.fields.rows.items }),
          execute: () => ({ sample: [] })
        }"#,
        )
        .await
        .unwrap();
    let mut run = |rows| {
        let inputs = Values::from([("data".into(), json!({ "rows": rows }))]);
        engine.execute("rows", &Values::new(), &inputs)
    };
    run(json!([])).unwrap();
    run(json!([[1], [2, 3]])).unwrap();
    let err = run(json!([[1, 2], [3, 4]])).unwrap_err().to_string();
    assert!(
        err.contains("rows.outputs.sample: expected length 2, got 0"),
        "{err}"
    );
}

#[tokio::test]
async fn live_edits_preserve_unaffected_caches_and_refresh_hidden_consumers() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        let calls = 0;
        export default {
          config: { value: 0 },
          inputs: () => ({}), outputs: () => ({out: "number", calls: "number"}),
          execute: ({ config: {value} }) => ({out: value, calls: ++calls})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "consumer",
            r#"
        let calls = 0;
        export default {
          config: {}, inputs: () => ({x: "number"}),
          outputs: () => ({out: "number", calls: "number"}),
          execute: ({ inputs: {x} }) => ({out: x, calls: ++calls})
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "nodes": [{"id":"a","kind":"source"}, {"id":"b","kind":"source"},
                  {"id":"c","kind":"consumer"}],
        "connections": [wire("a","out","c","x")]
    }));
    let mut live = engine.live(&g).unwrap();
    let preview = ["c".to_string()];
    assert!(!live.refresh(&preview).unwrap());
    assert_eq!(live.results().len(), 1);
    assert_eq!(live.results()["c"]["calls"], 1);
    let all = ["a".into(), "b".into(), "c".into()];
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["a"]["calls"], 1);
    assert_eq!(live.results()["b"]["calls"], 2);
    assert_eq!(live.results()["c"]["calls"], 1);

    g.nodes[0].config.insert("value".into(), json!(42));
    live.update(&g).unwrap();
    live.refresh(&all[..2]).unwrap();
    assert_eq!(live.results()["a"]["calls"], 3);
    assert_eq!(live.results()["b"]["calls"], 2);
    assert!(!live.results().contains_key("c"));
    live.refresh(&preview).unwrap();
    assert_eq!(live.results()["c"]["out"], 42);
    assert_eq!(live.results()["c"]["calls"], 2);

    g.connections[0].from.node = "b".into();
    live.update(&g).unwrap();
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["c"]["out"], 0);
    assert_eq!(live.results()["c"]["calls"], 3);
    assert_eq!(live.results()["b"]["calls"], 2);
    g.connections[0].from.port = "missing".into();
    assert!(live.update(&g).is_err());
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["c"]["calls"], 3);
}

#[tokio::test]
async fn edits_of_a_sleeping_graph_run_only_what_they_change() {
    let mut engine = Engine::new().unwrap();
    for kind in ["source", "consumer"] {
        let source = r#"let calls = 0;
            export default {
                config: { value: 1 }, inputs: { x: number() },
                outputs: { out: number(), report: string() },
                execute({ config: { value }, inputs: { x } }) {
                    const out = value + (x ?? 0);
                    return { out, report: out + " after " + ++calls };
                },
            }"#;
        engine.register(kind, source).await.unwrap();
    }
    let mut g = graph(json!({
        "nodes": [{"id":"a","kind":"source"}, {"id":"b","kind":"consumer"}, {"id":"other","kind":"source"}],
        "connections": [wire("a","out","b","x")]
    }));
    let ids = ["a", "b", "other"].map(String::from);
    let report = serde_json::from_value(json!({"node":"b","port":"report"})).unwrap();
    let mut live = engine.live(&g).unwrap();
    let mut now = std::time::Duration::ZERO;
    assert_eq!(live.advance_to(now, 1).unwrap().next, None);
    let mut edit = |edits: &[(usize, i32)], tick: bool, expected: &str| {
        for &(node, value) in edits {
            g.nodes[node].config.insert("value".into(), json!(value));
            live.update(&g).unwrap();
        }
        let progress = if tick {
            live.step()
        } else {
            live.advance_to(now, 1)
        }
        .unwrap();
        now = std::time::Duration::from_secs_f64(progress.time);
        assert_eq!(progress.steps, usize::from(tick));
        let frame = live.present(&ids, Some(&report)).unwrap();
        assert_eq!(frame.sample.unwrap(), format!("{expected:?}"));
        assert!(frame.errors.is_empty());
    };
    edit(&[], false, "2 after 1");
    edit(&[(1, 5)], false, "6 after 2");
    edit(&[(2, 3)], false, "6 after 2");
    edit(&[(2, 4), (2, 5)], false, "6 after 2");
    edit(&[(0, 2)], false, "7 after 3");
    edit(&[(0, 3), (2, 6)], false, "8 after 4");
    edit(&[(0, 9), (0, 3)], false, "8 after 4");
    edit(&[(1, 6)], false, "9 after 5");
    edit(&[], true, "9 after 5");
    edit(&[(2, 7)], false, "9 after 5");
    edit(&[(1, 7)], true, "10 after 6");
    edit(&[], true, "10 after 6");
}

#[tokio::test]
async fn live_clock_is_shared_and_only_changed_ports_wake_consumers() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "clock",
            r#"
        let calls = 0;
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({fixed: vector(1), tick: vector(1), timing: vector(2)}),
          execute(context) {
            if (!Object.isFrozen(context)) throw Error("mutable context");
            return {fixed: [7], tick: [++calls], timing: [performance.now(), Date.now()]};
          }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "read",
            r#"
        let calls = 0;
        export default {
          config: {}, inputs: () => ({x: vector(1)}),
          outputs: () => ({calls: "number", x: "number"}),
          execute: ({ inputs: {x} }) => ({calls: ++calls, x: x[0]})
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "simulation_hz": 1000,
        "nodes": [{"id":"t","kind":"clock"}, {"id":"other","kind":"clock"},
                  {"id":"fixed","kind":"read"}, {"id":"changing","kind":"read"}],
        "connections": [wire("t","fixed","fixed","x"), wire("t","tick","changing","x")]
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = [
        "fixed".into(),
        "changing".into(),
        "t".into(),
        "other".into(),
    ];
    assert!(live.refresh(&ids).unwrap());
    assert_eq!(live.results()["t"]["timing"], json!([0, 0]));
    assert_eq!(live.results()["other"]["timing"], json!([0, 0]));
    let fixed = live.results()["fixed"].clone();
    let count = live.results()["changing"]["calls"].clone();
    assert!(live.refresh(&ids).unwrap());
    assert_eq!(live.results()["t"]["timing"], json!([1, 1]));
    assert_eq!(live.results()["other"]["timing"], json!([1, 1]));
    assert_eq!(live.results()["fixed"], fixed);
    assert_ne!(live.results()["changing"]["calls"], count);
    assert!(!live.refresh(&[]).unwrap());
    assert!(live.results().is_empty());
    assert!(live.refresh(&ids[..2]).unwrap());
    assert_eq!(live.results()["changing"]["x"], 5);
}

#[tokio::test]
async fn live_output_failure_clears_only_its_branch_and_recovers_next_frame() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({samples: vector()}),
          execute: () => ({samples: Array(performance.now() + 1).fill(0)})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "bad",
            r#"
        export default {
          config: {}, inputs: () => ({samples: vector()}),
          outputs: ({ shapes: {samples} }) => ({out: samples}),
          execute: ({ inputs: {samples} }) => ({out: samples.length === 2 ? [] : samples})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    let g = graph(json!({
        "simulation_hz": 1000,
        "nodes": [{"id":"s","kind":"source"}, {"id":"b","kind":"bad"},
                  {"id":"r","kind":"repeat"}, {"id":"good","kind":"repeat"}],
        "connections": [wire("s","samples","b","samples"),wire("b","out","r","samples"),
                        wire("s","samples","good","samples")]
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["r".into(), "good".into()];
    assert!(live.refresh(&ids).unwrap());
    assert_eq!(live.results()["r"]["repeated"], json!([0, 0]));
    assert!(live.refresh(&ids).unwrap());
    assert!(live.errors()["b"].contains("b.outputs.out: expected length 2"));
    assert!(live.results()["r"]["repeated"].is_null());
    assert_eq!(live.results()["good"]["repeated"], json!([0, 0, 0, 0]));
    assert!(live.refresh(&ids).unwrap());
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["r"]["repeated"], json!([0, 0, 0, 0, 0, 0]));
}

#[tokio::test]
async fn open_sinks_also_demand_their_hidden_inputs() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("pulse", library_node("pulse"))
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"
        export default {
          config: {}, inputs: () => ({a: number(), b: number()}),
          outputs: () => ({}), execute({ inputs: {a,b} }) { if (a === null || b !== null) throw Error("sink ran"); return {}; }
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "nodes": [{"id":"p","kind":"pulse"}, {"id":"s","kind":"sink"}],
        "connections": [wire("p","value","s","a")]
    }));
    let mut live = engine.live(&g).unwrap();
    assert!(live.refresh(&["s".into()]).unwrap());
    assert!(live.errors().is_empty());
    g.connections
        .push(serde_json::from_value(wire("p", "value", "s", "b")).unwrap());
    live.update(&g).unwrap();
    assert!(live.refresh(&[]).unwrap());
    assert!(live.errors()["s"].contains("sink ran"));
    g.connections.pop();
    live.update(&g).unwrap();
    assert!(live.refresh(&[]).unwrap());
    assert!(live.errors().is_empty());
}

#[tokio::test]
async fn clocks_work_outside_the_editor() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default {
        config: {}, inputs: () => ({}),
        outputs: () => ({now:"number"}), execute: () => ({now: performance.now()})
    }"#;
    engine.register("clock", source).await.unwrap();
    assert_eq!(
        engine
            .execute("clock", &Values::new(), &Values::new())
            .unwrap()["now"],
        0
    );
    let mut plan = engine.compile(&single("clock")).unwrap();
    assert_eq!(plan.run().unwrap()["n"]["now"], 0);
    assert_eq!(plan.run().unwrap()["n"]["now"], 1000. / 120.);
}

#[tokio::test]
async fn interrupting_a_slow_frame_allows_the_next_config_to_run() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "slow",
            r#"
        export default {
          config: {slow: true},
          inputs: () => ({}), outputs: () => ({ok: "boolean"}),
          execute({ config: {slow} }) {
            for (let i = 0; slow && i < 5e9; i++);
            return {ok: !slow};
          }
        }"#,
        )
        .await
        .unwrap();
    let mut g = single("slow");
    let mut live = engine.live(&g).unwrap();
    let interrupt = live.interrupt_handle();
    let cancel = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(interrupt.terminate_execution());
        interrupt
    });
    let ids = ["n".into()];
    assert!(live.refresh(&ids).is_err());
    assert!(cancel.join().unwrap().cancel_terminate_execution());
    g.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&g).unwrap();
    assert!(!live.refresh(&ids).unwrap());
    assert_eq!(live.results()["n"]["ok"], true);
}

#[tokio::test]
async fn a_list_is_as_long_as_its_inputs_and_waits_for_all_of_them() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("vector", library_node("vector"))
        .await
        .unwrap();
    engine
        .register(
            "n",
            "export default {config:{v:1},outputs:{v:number(),none:number()},execute:({config})=>({v:config.v,none:null})}",
        )
        .await
        .unwrap();
    let wire = |from: &str, port: &str, to: &str| json!({"from":{"node":from,"port":port},"to":{"node":"v","port":to}});
    let mut plan = engine.live(&Graph::default()).unwrap();
    for (wires, expected) in [
        (vec![], json!([])),
        (vec![wire("a", "v", "in0")], json!([-1.5])),
        (
            vec![wire("a", "v", "in10"), wire("b", "v", "in2")],
            json!([4, -1.5]),
        ),
        (
            vec![wire("a", "v", "in0"), wire("b", "none", "in1")],
            json!(null),
        ),
    ] {
        let length = wires.len() as u32;
        let g = serde_json::from_value(json!({"nodes":[
            {"id":"a","kind":"n","config":{"v":-1.5}},{"id":"b","kind":"n","config":{"v":4}},
            {"id":"v","kind":"vector"}
        ],"connections":wires}))
        .unwrap();
        plan.update(&g).unwrap();
        plan.refresh(&["v".into()]).unwrap();
        assert_eq!(plan.results()["v"]["value"], expected);
        assert_eq!(
            plan.interfaces()["v"].outputs["value"],
            Shape::Array {
                length: ArrayLength::Fixed(length),
                items: Box::new(Shape::Number),
                vector: (2..=4).contains(&length),
                name: None,
            }
        );
    }
}

#[tokio::test]
async fn a_list_holds_the_type_of_its_first_cable() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("list", library_node("vector")),
        ("repeat", library_node("repeat")),
        (
            "numbers",
            "export default {inputs:{samples:vector()}}".into(),
        ),
        (
            "s",
            r#"export default {
              outputs: { n: number(), none: number(), text: string(), pick: choice("a", "b"),
                color: rgb(), pair: vector(2), maybe: union(literal(null), string()),
                mixed: union(number(), string()), unknown: any() },
              execute: () => ({ n: 2, none: null, text: "hi", pick: "b", color: [1, 0, 0.5],
                pair: [3, 4], maybe: "yes", mixed: 1, unknown: null }),
            }"#
            .into(),
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = |ports: &[&str], repeated: bool| -> Graph {
        let mut wires: Vec<_> = ports
            .iter()
            .enumerate()
            .map(|(i, port)| json!({"from":{"node":"s","port":port},"to":{"node":"l","port":format!("in{i}")}}))
            .collect();
        if repeated {
            wires.push(
                json!({"from":{"node":"l","port":"value"},"to":{"node":"r","port":"samples"}}),
            );
        }
        serde_json::from_value(json!({"nodes":[
            {"id":"s","kind":"s"},{"id":"l","kind":"list"},{"id":"r","kind":"repeat"}
        ],"connections":wires}))
        .unwrap()
    };
    let numbers = |length: Value| json!({"length":length,"items":"number","vector":true});
    let mut plan = engine.live(&Graph::default()).unwrap();
    for (ports, items, value) in [
        (
            &["color", "color"][..],
            json!({"length":3,"items":"number","vector":true,"name":"color"}),
            json!([[1, 0, 0.5], [1, 0, 0.5]]),
        ),
        (
            &["color", "pair"],
            numbers(json!("*")),
            json!([[1, 0, 0.5], [3, 4]]),
        ),
        (
            &["text", "pick", "maybe"],
            json!("string"),
            json!(["hi", "b", "yes"]),
        ),
        (&["unknown", "text"], json!("string"), json!(null)),
        (&["unknown"], json!("any"), json!(null)),
        (&["none", "n", "n", "n", "n"], json!("number"), json!(null)),
    ] {
        plan.update(&graph(ports, false)).unwrap();
        plan.refresh(&["l".into()]).unwrap();
        assert_eq!(plan.results()["l"]["value"], value, "{ports:?}");
        assert_eq!(
            serde_json::to_value(&plan.interfaces()["l"].outputs["value"]).unwrap(),
            json!({"length":ports.len(),"items":items}),
            "{ports:?}"
        );
    }
    for (ports, message) in [
        (
            &["n", "text"][..],
            "Item 2 is text, but item 1 is a number. A list holds one type.",
        ),
        (
            &["color", "n"],
            "Item 2 is a number, but item 1 is a color. A list holds one type.",
        ),
        (
            &["mixed"],
            "Item 1 can be a number or text. A list holds one type.",
        ),
    ] {
        let error = plan.update(&graph(ports, false)).unwrap_err().to_string();
        assert!(error.ends_with(message), "{error}");
    }
    for (ports, result, numeric) in [
        (&["n", "n"][..], json!([2, 2, 2, 2]), true),
        (&["none"], json!(null), true),
        (&["text", "pick"], json!(["hi", "hi", "b", "b"]), false),
        (
            &["pair", "color"],
            json!([[3, 4], [3, 4], [1, 0, 0.5], [1, 0, 0.5]]),
            true,
        ),
    ] {
        let mut repeated = graph(ports, true);
        plan.update(&repeated).unwrap();
        plan.refresh(&["r".into()]).unwrap();
        assert_eq!(plan.results()["r"]["repeated"], result);
        let shape = serde_json::to_value(&plan.interfaces()["r"].outputs["repeated"]).unwrap();
        assert_eq!(shape["length"], 2 * ports.len());
        let source = serde_json::to_value(&plan.interfaces()["l"].outputs["value"]).unwrap();
        assert_eq!(shape["items"], source["items"]);
        repeated
            .nodes
            .push(serde_json::from_value(json!({"id":"sink","kind":"numbers"})).unwrap());
        repeated
            .connections
            .push(serde_json::from_value(wire("r", "repeated", "sink", "samples")).unwrap());
        assert_eq!(plan.update(&repeated).is_ok(), numeric);
    }
    let mut huge = graph(&["n", "n"], true);
    huge.nodes[2]
        .config
        .insert("copies".into(), json!(u32::MAX));
    plan.update(&huge).unwrap();
    plan.refresh(&["r".into()]).unwrap();
    assert!(plan.results()["r"]["repeated"].is_null());
}

#[tokio::test]
async fn component_settings_are_checked_frozen_and_define_the_output_length() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "vector",
            r#"export default {
              inputs: { value: input({ components: "*" }, [0, 0, 0]) },
              outputs: { value: { components: "*" } },
              execute: ({ forward }) => forward("value"),
            }"#,
        )
        .await
        .unwrap();
    let mut g = single("vector");
    let mut plan = engine.live(&g).unwrap();
    for value in [json!([]), json!([-1.25, 1.5]), json!([0, 1, 2, 3])] {
        g.nodes[0].config.insert("value".into(), value.clone());
        plan.update(&g).unwrap();
        plan.refresh(&["n".into()]).unwrap();
        assert_eq!(plan.results()["n"]["value"], value);
        assert_eq!(
            plan.interfaces()["n"].outputs["value"],
            Shape::Array {
                length: ArrayLength::Fixed(value.as_array().unwrap().len() as u32),
                items: Box::new(Shape::Number),
                vector: true,
                name: None,
            }
        );
    }
    drop(plan);

    let mut engine = Engine::new().unwrap();
    let source = r#"
        const v = [0.5];
        function check({point}) {
          if(!Object.isFrozen(point)) throw Error("mutable setting");
        }
        export default {
          config: { point: v },
          validate({ config: {point} }) {
            if (!Array.isArray(point) || !point.every(x => Number.isFinite(x) && x >= 0 && x <= 1)) throw Error("invalid");
          },
          inputs({ config }){check(config); v[0] = 4; return {};},
          outputs({ config }){check(config); return {p:vector()};},
          execute({ config }){check(config);return {p:config.point};}
        }"#;
    for invalid in ["[NaN]", "[Infinity]", "['1']", "[2]", "[,,]", "0"] {
        assert!(
            engine
                .register("v", source.replace("[0.5]", invalid))
                .await
                .is_err()
        );
    }
    engine.register("v", source).await.unwrap();
    let mut g = single("v");
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["n"]["p"], json!([0.5]));
    drop(plan);
    for invalid in [json!([1.5]), json!([-1]), json!([null]), json!("abc")] {
        g.nodes[0].config.insert("point".into(), invalid);
        assert!(engine.check(&g).is_err());
    }
    assert_eq!(
        engine.execute("v", &Values::new(), &Values::new()).unwrap()["p"],
        json!([0.5])
    );
}

#[tokio::test]
async fn open_and_null_ports_run_in_standalone_compiled_and_live_graphs() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          config: {}, inputs: () => ({}),
          outputs: () => ({ samples: vector(), active: "boolean" }),
          execute() {
            const now = performance.now();
            if (now === 0) return null;
            return { samples: now % 2 ? [now] : null, active: true };
          }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    engine
        .register(
            "read",
            r#"
        export default {
          config: {}, inputs: () => ({ x: vector(), open: vector(), active: "boolean" }),
          outputs: () => ({ n: "number", active: "boolean" }),
          execute({ inputs: {x, open, active} }) {
            if (open !== null) throw Error("unwired socket");
            return { n: x === null ? -1 : x.length, active };
          }
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "simulation_hz": 1000,
        "nodes":[{"id":"s","kind":"source"},{"id":"r","kind":"repeat"},{"id":"n","kind":"read"}],
        "connections":[wire("s","samples","r","samples"),wire("r","repeated","n","x"),wire("s","active","n","active")]
    }));
    let expected = [
        json!({"n":-1,"active":null}),
        json!({"n":2,"active":true}),
        json!({"n":-1,"active":true}),
    ];
    assert_eq!(
        serde_json::to_value(
            engine
                .execute("read", &Values::new(), &Values::new())
                .unwrap()
        )
        .unwrap(),
        expected[0]
    );
    let mut plan = engine.compile(&g).unwrap();
    for value in &expected {
        let results = plan.run().unwrap();
        assert_eq!(&serde_json::to_value(&results["n"]).unwrap(), value);
        assert_eq!(results["r"]["repeated"].is_null(), value["n"] == -1);
    }
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    for value in expected {
        assert!(live.refresh(&["n".into()]).unwrap());
        assert!(live.errors().is_empty());
        assert_eq!(serde_json::to_value(&live.results()["n"]).unwrap(), value);
    }
}

#[tokio::test]
async fn an_input_or_setting_that_its_mode_does_not_use_stays_but_has_no_effect() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "text",
            r#"export default {outputs:{value:"string"},execute:()=>({value:"Ring"})}"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "number",
            r#"export default {outputs:{value:"number"},execute:()=>({value:9})}"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "layout",
            r#"export default {
          config:{plain:"On", note:"Hi"},
          inputs:{
            guide:any(), kind:input(string(),"Line"), radius:input(number(),2), at:input(components("x","y"),[1,2]),
            rows:input(number(),3), extra:number(),
          },
          when:{
            radius:{kind:"Ring"}, at:{kind:["Line","Ring"], guide:false}, rows:{kind:"Grid", guide:false}, extra:{plain:"Off"},
            note:{plain:"Off"},
          },
          outputs:{value:any()},
          display:() => [ui.number("radius"), ui.number("rows")],
          execute:({inputs:{radius,at,extra}}) => ({value:[radius, at[0], extra]}),
        }"#,
        )
        .await
        .unwrap();
    let cases = [
        (json!({}), vec![], "extra note radius rows", [2, 1, 0]),
        (
            json!({"plain":"Off"}),
            vec!["extra"],
            "radius rows",
            [2, 1, 9],
        ),
        (
            json!({"kind":"Ring"}),
            vec!["radius"],
            "extra note rows",
            [9, 1, 0],
        ),
        (
            json!({"kind":"Grid"}),
            vec!["radius", "at.x", "extra"],
            "at at.x at.y extra note radius",
            [2, 1, 0],
        ),
        (
            json!({"kind":"Ring"}),
            vec!["guide", "at.x"],
            "at at.x at.y extra note rows",
            [2, 1, 0],
        ),
        (json!({}), vec!["kind"], "extra note", [2, 1, 0]),
    ];
    let mut live = engine.live(&graph(json!({"nodes":[]}))).unwrap();
    for (config, cabled, unused, value) in cases {
        let wires = cabled.iter().map(|port| {
            let from = if *port == "kind" { "t" } else { "x" };
            wire(from, "value", "n", port)
        });
        let graph = graph(json!({
            "nodes":[{"id":"t","kind":"text"},{"id":"x","kind":"number"},{"id":"n","kind":"layout","config":config}],
            "connections":wires.collect::<Vec<_>>()
        }));
        live.update(&graph).unwrap();
        live.refresh(&["n".into()]).unwrap();
        let spec = &live.interfaces()["n"];
        let names: Vec<_> = spec.unused.iter().map(String::as_str).collect();
        assert_eq!(names.join(" "), unused, "{config} {cabled:?}");
        assert_eq!(spec.inputs.len(), 8);
        let shown = &live.displays(&["n".into()]).unwrap()["n"];
        assert_eq!(shown["widgets"].as_array().unwrap().len(), 3, "{shown}");
        let sum: Vec<_> = live.results()["n"]["value"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap_or(0))
            .collect();
        assert_eq!(sum, value, "{config} {cabled:?}");
    }
}

#[tokio::test]
async fn display_tracks_input_reads_and_binds_the_requested_port_before_and_after_execution() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          config:{}, inputs:()=>({}),
          outputs:()=>({first:"number", vector:vector(2)}),
          execute() {
            const now = performance.now();
            return {first:12,vector:now===1?null:[now,2]};
          }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "view",
            r#"
        export default {
          config:{gain:2}, inputs:()=>({pos:vector()}),
          outputs:()=>({scaled:vector(2)}),
          display({ config, ports: {pos} }) {
            if (!Object.isFrozen(config) || !Object.isFrozen(pos.shape)) throw Error("mutable");
            return [
              ui.text([pos.connected, pos.shape.length, pos.value?.[0] ?? "empty"].join("/")),
              ui.row([ui.direction(ui.input("pos")),ui.vector(ui.output("scaled"))]),
              ui.details([ui.number(ui.bind("gain"),{min:0,max:1})])
            ];
          },
          execute({ inputs: {pos}, config: {gain} }) {return {scaled:pos?.map(v=>v*gain) ?? null}}
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "simulation_hz": 1000,
        "nodes":[{"id":"s","kind":"source"},{"id":"v","kind":"view"}],
        "connections":[wire("s","vector","v","pos")]
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["v".into()];
    let before = live.displays(&ids).unwrap();
    assert_eq!(before["v"]["widgets"][0]["text"], "true/2/empty");
    assert_eq!(before["v"]["widgets"][2]["children"][0]["binding"], "gain");
    for (i, label) in ["true/2/0", "true/2/empty", "true/2/2"].iter().enumerate() {
        live.step().unwrap();
        let frame = live.render(&ids).unwrap();
        assert!(frame.animate && frame.errors.is_empty());
        let d = &frame.displays["v"];
        assert_eq!(d["widgets"][0]["text"], *label);
        if i == 1 {
            assert_eq!(d["output"], json!({"scaled":null}));
        } else {
            assert_eq!(d["input"]["pos"], json!([i, 2]));
            assert_eq!(d["output"]["scaled"], json!([i * 2, 4]));
        }
    }
    g.connections.clear();
    live.update(&g).unwrap();
    let frame = live.render(&ids).unwrap();
    assert!(!frame.animate);
    assert_eq!(frame.displays["v"]["widgets"][0]["text"], "false/*/empty");
}

#[tokio::test]
async fn displays_follow_deliveries_without_advancing_the_graph() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "delivery",
            r#"
            let draws = 0;
            export default {
              delay: "wait", inputs: { wait: input(number(), 0.05), value: input(number(), 7) },
              outputs: { value: number() },
              execute: ({inputs}) => ({ value: inputs.value }),
              display: ({ports, output}) => [
                ui.text([++draws, ports.value.value, output("value") ?? "empty"].join("/"))
              ]
            }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("delivery")).unwrap();
    let ids = ["n".into()];
    for (ms, expected) in [(0, "1/7/empty"), (49, "1/7/empty"), (50, "2/7/7")] {
        live.advance_to(std::time::Duration::from_millis(ms), 50)
            .unwrap();
        for _ in 0..2 {
            let frame = live.present(&ids, None).unwrap();
            assert_eq!(frame.displays["n"]["widgets"][0]["text"], expected);
        }
    }
}

#[tokio::test]
async fn wire_inspection_samples_an_offscreen_output_once_per_tick() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "ticker",
            r#"
        let calls = 0;
        export default {
          outputs: () => ({ calls: number() }),
          execute: () => ({ calls: performance.now() < 0 ? null : ++calls })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "reader",
            r#"
        export default {
          inputs: () => ({ value: number() }),
          outputs: () => ({ echo: number() }),
          display: () => [ui.plot(ui.output("echo"))],
          execute: ({ inputs: { value } }) => ({ echo: value })
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "nodes":[{"id":"t","kind":"ticker"},{"id":"r","kind":"reader"}],
        "connections":[wire("t","calls","r","value")]
    }));
    let mut live = engine.live(&g).unwrap();
    let output = &g.connections[0].from;
    for i in 1..=3 {
        live.step().unwrap();
        let frame = live.render_inspecting(&["r".into()], Some(output)).unwrap();
        assert!(frame.animate);
        assert_eq!(frame.sample, Some(i.to_string()));
        assert!(frame.flowing.contains(output));
        assert_eq!(frame.displays["r"]["output"]["echo"], i);
        assert!(!frame.displays.contains_key("t"));
    }
    let frame = live.render_inspecting(&[], Some(output)).unwrap();
    assert_eq!(frame.sample.as_deref(), Some("3"));
    assert!(frame.displays.is_empty());
    let idle = live.render(&[]).unwrap();
    assert!(!idle.animate && idle.sample.is_none());
}

#[tokio::test]
async fn wire_flow_tracks_null_per_output_even_without_preview_bindings() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "values",
            r#"
        export default {
            outputs: () => ({ x: number(), flag: boolean(), text: string() }),
            execute() {
                return { x: performance.now() % 2 ? null : 0, flag: false, text: "" };
            }
        }
    "#,
        )
        .await
        .unwrap();
    let mut g = single("values");
    g.simulation_hz = 1000;
    let mut live = engine.live(&g).unwrap();
    for on in [true, false, true] {
        live.step().unwrap();
        let frame = live.render(&["n".into()]).unwrap();
        let active = |port: &str| {
            frame.flowing.contains(&gemma::Endpoint {
                node: "n".into(),
                port: port.into(),
            })
        };
        assert_eq!(active("x"), on);
        assert!(active("flag") && active("text"));
    }
}

#[tokio::test]
async fn wire_samples_preserve_null_and_bound_large_values() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "values",
            r#"
        export default {
          outputs: () => ({ empty: number(), text: string(), list: vector(), sound: audio() }),
          execute: () => ({
            empty: null, text: "one\ntwo", list: Array.from({length:1000}, (_,i) => i),
            sound: createAudio({channels:2, sampleRate:48000}, [0,1,0,1])
          })
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("values")).unwrap();
    for (port, expected) in [
        ("empty", "null"),
        ("text", r#""one\ntwo""#),
        ("list", "[0, 1, 2, 3, 4, 5, … +994]"),
        ("sound", "2ch · 48000 Hz · 2 frames"),
    ] {
        let output = gemma::Endpoint {
            node: "n".into(),
            port: port.into(),
        };
        let frame = live.render_inspecting(&[], Some(&output)).unwrap();
        assert!(frame.errors.is_empty(), "{:?}", frame.errors);
        assert_eq!(frame.sample.as_deref(), Some(expected));
    }
}

#[tokio::test]
async fn display_errors_are_local_and_symbolic_previews_reuse_layouts() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "plot",
            r#"
        let calls = 0;
        export default {
          config:{}, inputs:()=>({}), outputs:()=>({unused:"number",level:"number"}),
          display() { return [ui.text(++calls), ui.plot(ui.output("level"))]; },
          execute() { return {unused:42, level:performance.now()}; }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "bad",
            r#"
        export default {
          config:{}, inputs:()=>({}), outputs:()=>({}),
          display(){return [ui.colorEditor("missing")]}, execute(){return {}}
        }"#,
        )
        .await
        .unwrap();
    let g = graph(
        json!({"simulation_hz": 1000, "nodes":[{"id":"b","kind":"bad"},{"id":"p","kind":"plot"}]}),
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["p".into(), "b".into()];
    live.displays(&ids).unwrap();
    for i in 0..3 {
        live.step().unwrap();
        let frame = live.render(&ids).unwrap();
        assert!(frame.errors.is_empty());
        assert!(
            frame.displays["b"]["error"]
                .as_str()
                .unwrap()
                .contains("missing")
        );
        assert_eq!(frame.displays["p"]["widgets"][0]["text"], "1");
        assert_eq!(frame.displays["p"]["output"], json!({"level":i}));
        assert_eq!(
            frame.displays["p"]["plots"]["output:level"],
            json!((0..=i).collect::<Vec<_>>())
        );
    }
}

#[tokio::test]
async fn node_names_are_display_metadata_and_fall_back_to_the_registration_key() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default {
        config:{}, inputs:()=>({}), outputs:()=>({}), execute:()=>({})
    }"#;
    engine.register("plain", source).await.unwrap();
    assert_eq!(engine.name("plain"), Some("plain"));
    for bad in ["42", "null", "'   '"] {
        assert!(
            engine
                .register(
                    "named",
                    source.replace("config:", &format!("name:{bad}, config:"))
                )
                .await
                .is_err()
        );
    }
    engine
        .register(
            "named",
            source.replace("config:", "name:'Linear Blend', config:"),
        )
        .await
        .unwrap();
    assert_eq!(engine.name("named"), Some("Linear Blend"));
    assert!(engine.config("named").unwrap().is_empty());
    let live = engine.live(&single("named")).unwrap();
    assert_eq!(live.name("named"), Some("Linear Blend"));
}

#[tokio::test]
async fn mix_weights_follow_input_indices_and_ignore_null_values() {
    let (mut engine, mut graph) = mixer();
    graph.nodes[0]
        .config
        .insert("weights".into(), json!({"in0":3, "in1":1}));
    assert_eq!(
        engine.compile(&graph).unwrap().run().unwrap()["blend"]["mean"],
        json!([0.75, 0, 0.25])
    );
    let inputs = Values::from([
        ("in0".into(), json!([0, 0, 1])),
        ("in1".into(), Value::Null),
        ("in2".into(), json!([1, 0, 0])),
    ]);
    let mut config = Values::new();
    for (weights, expected) in [
        (json!({"in0":3, "in1":100}), json!([0.25, 0, 0.75])),
        (json!({"in0":0, "in1":100, "in2":0}), json!([0.5, 0, 0.5])),
        (json!({"in0":0, "in1":0, "in2":1}), json!([1, 0, 0])),
    ] {
        config.insert("weights".into(), weights);
        assert_eq!(
            engine
                .execute("@gemma/graphics#mix", &config, &inputs)
                .unwrap()["mean"],
            expected
        );
    }
    for bad in [
        json!(-1),
        json!([1]),
        json!({"in0":-1}),
        json!({"in0":null}),
        json!({"in0":"1"}),
    ] {
        config.insert("weights".into(), bad);
        assert!(engine.resolve("@gemma/graphics#mix", &config).is_err());
    }
}

#[tokio::test]
async fn a_widget_can_align_both_ports_and_keep_its_live_preview() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "aligned",
            r#"
        export default {
          config: {}, inputs: () => ({ x: vector() }), outputs: () => ({ x: vector() }),
          display: () => [ui.ports(ui.vector(ui.output("x")), { input: "x", output: "x" })],
          execute: () => ({ x: [1, 2] })
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("aligned")).unwrap();
    let frame = live.render(&["n".into()]).unwrap();
    let display = &frame.displays["n"];
    let widget = &display["widgets"][0];
    assert_eq!(widget["input"], "x");
    assert_eq!(widget["output"], "x");
    assert_eq!(display["output"]["x"], json!([1, 2]));
}

#[tokio::test]
async fn invalid_widgets_only_affect_the_display() {
    for (kind, widgets, error) in [
        (
            "negative",
            r#"ui.length("weights", { min: -1 })"#,
            "non-negative integer list lengths",
        ),
        (
            "fractional",
            r#"ui.length("weights", { max: 1.5 })"#,
            "non-negative integer list lengths",
        ),
        (
            "position",
            r#"ui.ports(ui.text("X"), { input: "x", at: 1.5 })"#,
            "expected a position from 0 to 1",
        ),
        (
            "role",
            r#"ui.ports(ui.text("X"), { input: "x", role: "needed" })"#,
            "role must be required, override or optional",
        ),
        (
            "output-role",
            r#"ui.ports(ui.text("X"), { output: "x", role: "optional" })"#,
            "only an input has a role",
        ),
        (
            "missing",
            r#"ui.ports(ui.text("X"), {})"#,
            "expected an input or output",
        ),
        (
            "unknown",
            r#"ui.ports(ui.text("X"), { output: "y" })"#,
            "unknown output y",
        ),
        (
            "duplicate",
            r#"ui.weights("weights", ["x"]), ui.ports(ui.text("X"), { input: "x" })"#,
            "duplicate input anchor x",
        ),
    ] {
        let code = format!(
            r#"
            export default {{
              config: {{ weights: [] }}, inputs: () => ({{ x: number() }}), outputs: () => ({{ x: number() }}),
              display: () => [{widgets}], execute: () => ({{ x: 0 }})
            }}"#
        );
        let mut engine = Engine::new().unwrap();
        engine.register(kind, &code).await.unwrap();
        let mut live = engine.live(&single(kind)).unwrap();
        let frame = live.render(&["n".into()]).unwrap();
        assert!(frame.errors.is_empty());
        let message = &frame.displays["n"]["error"];
        assert!(
            message.as_str().is_some_and(|s| s.contains(error)),
            "{message}"
        );
    }
}

#[tokio::test]
async fn minimal_modules_get_defaults_while_explicit_contracts_remain_checked() {
    let mut engine = Engine::new().unwrap();
    engine.register("empty", "export default {}").await.unwrap();
    let empty = Values::new();
    let interface = engine.resolve("empty", &empty).unwrap();
    assert!(
        interface.inputs.is_empty() && interface.outputs.is_empty() && interface.config.is_empty()
    );
    assert!(engine.execute("empty", &empty, &empty).unwrap().is_empty());
    engine
        .register(
            "stub",
            r#"export default {
        config: { message: "hello", number: 1, enabled: true },
        outputs: () => ({ p: number() })
    }"#,
        )
        .await
        .unwrap();
    assert!(engine.execute("stub", &empty, &empty).unwrap()["p"].is_null());
    assert!(engine.metadata("stub").unwrap().icon.starts_with("<svg"));
    for source in [
        "export default { tags: [2] }",
        "export default { description: false }",
        "export default { accent: 'xyz' }",
        "export default { icon: {} }",
        "export default { icon: 'camera' }",
        "export default { icon: 'camera.svg' }",
        "export default { icon: 'T' }",
        "export default { config: null }",
    ] {
        assert!(engine.register("bad", source).await.is_err(), "{source}");
    }
    let mut live = engine.live(&single("stub")).unwrap();
    let display = live.displays(&["n".into()]).unwrap();
    let widgets = display["n"]["widgets"].as_array().unwrap();
    assert_eq!(
        widgets
            .iter()
            .map(|w| w["type"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["textEditor", "number", "toggle"]
    );
}

#[tokio::test]
async fn a_text_can_have_any_line_break() {
    let text = "one\u{2028}two\u{2029}three\u{85}four\r\nfive\u{b}";
    let mut engine = Engine::new().unwrap();
    engine.register("text", library_node("text")).await.unwrap();
    let mut plan = engine
        .compile(&graph(
            json!({"nodes":[{"id":"n","kind":"text","config":{"text":text}}]}),
        ))
        .unwrap();
    for _ in 0..3 {
        assert_eq!(plan.run().unwrap()["n"]["text"], text);
    }
}

#[tokio::test]
async fn trig_uses_radians_by_default_and_degrees_when_selected() {
    let mut engine = Engine::new().unwrap();
    engine.register("trig", library_node("trig")).await.unwrap();
    let root = 3_f64.sqrt();
    for (name, at_thirty, quadrants) in [
        ("sin", 0.5, [Some(0.), Some(1.), Some(0.), Some(-1.)]),
        ("cos", root / 2., [Some(1.), Some(0.), Some(-1.), Some(0.)]),
        ("tan", 1. / root, [Some(0.), None, Some(0.), None]),
        ("cot", root, [None, Some(0.), None, Some(0.)]),
        ("sec", 2. / root, [Some(1.), None, Some(-1.), None]),
        ("csc", 2., [None, Some(1.), None, Some(-1.)]),
    ] {
        for (unit, quarter) in [(None, std::f64::consts::FRAC_PI_2), (Some("Degrees"), 90.)] {
            let mut config = Values::from([("function".into(), json!(name))]);
            config.extend(unit.map(|unit| ("unit".into(), json!(unit))));
            assert!(engine.execute("trig", &config, &Values::new()).unwrap()["value"].is_null());
            let mut sample = |value: f64| {
                let inputs = Values::from([("value".into(), json!(value))]);
                engine.execute("trig", &config, &inputs).unwrap()["value"].as_f64()
            };
            assert!(
                (sample(quarter / 3.).unwrap() - at_thirty).abs() < 1e-12,
                "{name}"
            );
            for n in -4_i32..=5 {
                let angle = quarter * n as f64;
                let expected = quadrants[n.rem_euclid(4) as usize];
                assert_eq!(sample(angle), expected, "{name} at {angle}");
                if expected.is_none() {
                    let a = sample(angle - 1e-9).unwrap();
                    let b = sample(angle + 1e-9).unwrap();
                    assert!(a.abs() > 1e8 && b.abs() > 1e8 && a.signum() != b.signum());
                }
            }
        }
    }
}

#[tokio::test]
async fn math_takes_one_or_two_operands_and_has_no_result_outside_its_domain() {
    let mut engine = Engine::new().unwrap();
    engine.register("math", library_node("math")).await.unwrap();
    let mut run = |op: Option<&str>, a: Value, b: Value| {
        let config = Values::from_iter(op.map(|op| ("op".into(), json!(op))));
        let mut inputs = Values::from([("a".into(), a), ("b".into(), b)]);
        inputs.retain(|_, value| !value.is_null());
        let value = engine.execute("math", &config, &inputs).unwrap()["value"].clone();
        assert!(value.as_f64() != Some(0.) || value.as_f64().unwrap().is_sign_positive());
        value.as_f64()
    };
    assert_eq!(run(None, json!(2), json!(3)), Some(5.));
    for (op, a, b, expected) in [
        ("add", 1e308, 1e308, None),
        ("subtract", 2., 5., Some(-3.)),
        ("subtract", 5., 2., Some(3.)),
        ("multiply", -0.5, 4., Some(-2.)),
        ("multiply", -1., 0., Some(0.)),
        ("divide", 1., 4., Some(0.25)),
        ("divide", 4., 1., Some(4.)),
        ("divide", 0., 5., Some(0.)),
        ("divide", 5., 0., None),
        ("divide", 0., 0., None),
        ("divide", 1e200, 1e-200, None),
        ("power", 2., 10., Some(1024.)),
        ("power", 10., 2., Some(100.)),
        ("power", 0., 0., Some(1.)),
        ("power", 0., -1., None),
        ("power", 4., 0.5, Some(2.)),
        ("power", -2., 3., Some(-8.)),
        ("power", -8., 1. / 3., None),
        ("power", 10., 400., None),
        ("power", 10., -400., Some(0.)),
        ("min", -2., 3., Some(-2.)),
        ("max", -2., 3., Some(3.)),
        ("mod", 0., 8., Some(0.)),
        ("mod", 8., 8., Some(0.)),
        ("mod", 9., 8., Some(1.)),
        ("mod", -1., 3., Some(2.)),
        ("mod", 50., 1., Some(0.)),
        ("mod", -0.25, 3., Some(2.75)),
        ("mod", 9007199254740991., 9007199254740990., Some(1.)),
        ("mod", 1e200, 2e200, Some(1e200)),
        ("mod", 1e-200, 2., Some(1e-200)),
        ("mod", -1e-200, 2., Some(0.)),
        ("mod", 5.5, 2.5, Some(0.5)),
        ("mod", 1., -3., Some(-2.)),
        ("mod", -1., -3., Some(-1.)),
        ("mod", 6., -3., Some(0.)),
        ("mod", 1., 0., None),
    ] {
        assert_eq!(run(Some(op), json!(a), json!(b)), expected, "{a} {op} {b}");
        assert_eq!(run(Some(op), Value::Null, json!(b)), None, "null {op} {b}");
        assert_eq!(run(Some(op), json!(a), Value::Null), None, "{a} {op} null");
    }
    for (op, a, expected) in [
        ("negate", 3., Some(-3.)),
        ("negate", 0., Some(0.)),
        ("abs", -3.5, Some(3.5)),
        ("floor", -2.5, Some(-3.)),
        ("ceil", 2.1, Some(3.)),
        ("ceil", -0.5, Some(0.)),
        ("round", 2.5, Some(3.)),
        ("round", -2.5, Some(-2.)),
        ("round", -0.4, Some(0.)),
        ("round", 0.49999999999999994, Some(0.)),
        ("sqrt", 2.25, Some(1.5)),
        ("sqrt", 0., Some(0.)),
        ("sqrt", -1., None),
        ("exp", 0., Some(1.)),
        ("exp", 1000., None),
        ("ln", 1., Some(0.)),
        ("ln", 0., None),
        ("ln", -1., None),
    ] {
        for b in [Value::Null, json!(0), json!(7)] {
            assert_eq!(run(Some(op), json!(a), b), expected, "{op} {a}");
        }
        assert_eq!(run(Some(op), Value::Null, json!(7)), None, "{op} null");
    }
    let empty = Values::from([("op".into(), Value::Null), ("a".into(), json!(1))]);
    assert!(
        engine.execute("math", &Values::new(), &empty).unwrap()["value"].is_null(),
        "a wired operation without a value"
    );
    for op in [json!("cosh"), json!("toString"), Value::Null] {
        let config = Values::from([("op".into(), op)]);
        assert!(engine.resolve("math", &config).is_err());
    }
    for op in ["add", "sqrt"] {
        let config = Values::from([("op".into(), json!(op))]);
        let spec = engine.resolve("math", &config).unwrap();
        assert_eq!(spec.inputs.keys().collect::<Vec<_>>(), ["a", "b", "op"]);
        assert_eq!(spec.unused.contains("b"), op == "sqrt");
        assert_eq!(spec.config, config);
    }
}

#[tokio::test]
async fn direction_angle_and_arrow_share_the_full_precision_output() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "direction",
            r#"export default {
                config: { direction: [1, 0] },
                outputs: { direction: components("x", "y") },
                execute: ({ config }) => ({ direction: config.direction }),
                display: () => [
                    ui.ports(ui.directionEditor("direction"), { output: "direction" }),
                    ui.angleEditor("direction"),
                ],
            }"#,
        )
        .await
        .unwrap();
    let mut graph = single("direction");
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".into()];
    let displays = live.displays(&ids).unwrap();
    let widgets = &displays["n"]["widgets"];
    assert_eq!(widgets[0]["output"], "direction");
    assert_eq!(widgets[0]["widget"]["binding"], "direction");
    assert_eq!(
        widgets[1],
        json!({"type": "angleEditor", "binding": "direction"})
    );
    let vector = json!([0.6, -0.8]);
    graph.nodes[0]
        .config
        .insert("direction".into(), vector.clone());
    live.update(&graph).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["n"]["direction"], vector);
}

#[tokio::test]
async fn live_exceptions_publish_null_on_every_port_and_keep_the_original_stack() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "bad",
            r#"
        function broken() { throw new RangeError("outside bounds"); }
        export default {
            outputs: () => ({ a: number(), b: string() }),
            execute: () => broken(),
            display: () => { throw new Error("also a display error"); }
        }
    "#,
        )
        .await
        .unwrap();
    engine
        .register(
            "reader",
            r#"
        export default {
            inputs: () => ({ a: number(), b: string() }),
            outputs: () => ({ result: boolean() }),
            execute: ({ inputs: {a,b} }) => ({ result: a === null && b === null })
        }
    "#,
        )
        .await
        .unwrap();
    let g = graph(
        json!({"nodes":[{"id":"bad","kind":"bad"},{"id":"reader","kind":"reader"}],
        "connections":[wire("bad","a","reader","a"),wire("bad","b","reader","b")]}),
    );
    let ids = ["bad".into(), "reader".into()];
    let mut live = engine.live(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["reader"]["result"], true);
    assert_eq!(
        serde_json::to_value(&live.results()["bad"]).unwrap(),
        json!({"a":null,"b":null})
    );
    let frame = live
        .render_inspecting(&ids, Some(&g.connections[0].from))
        .unwrap();
    assert_eq!(frame.sample.as_deref(), Some("null"));
    assert!(!frame.flowing.contains(&g.connections[0].from));
    assert_eq!(frame.errors.len(), 1);
    let trace = &frame.errors["bad"];
    assert!(
        trace.contains("RangeError: outside bounds")
            && trace.contains("broken (gemma:///node-1.js:2:"),
        "{trace}"
    );
    assert!(
        frame.displays["bad"]["error"]
            .as_str()
            .unwrap()
            .contains("also a display error")
    );
}

#[tokio::test]
async fn runaway_editor_callbacks_are_isolated_and_recover_after_an_edit() {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.js"),
        std::time::Duration::from_millis(200),
    )
    .unwrap();
    engine
        .register(
            "slow",
            r#"
        export default {
            config: { slow: true },
            outputs: () => ({ a: number() }),
            execute({ config: {slow} }) { while(slow) {} return {a:3}; },
            display({ config: {slow} }) { while(slow) {} return []; }
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!({"nodes":[{"id":"bad","kind":"slow"},{"id":"ok","kind":"slow","config":{"slow":false}}]}),
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["bad".into(), "ok".into()];
    let frame = live.render(&ids).unwrap();
    assert!(frame.errors["bad"].contains("timed out"));
    assert!(
        frame.displays["bad"]["error"]
            .as_str()
            .unwrap()
            .contains("timed out")
    );
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["ok"]["a"], 3);
    assert!(live.results()["bad"]["a"].is_null());
    g.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["bad"]["a"], 3);
}

#[tokio::test]
async fn execute_receives_null_and_returns_a_named_struct_even_with_one_output() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "scale",
            r#"
        let calls = 0;
        const ports = { x: number() };
        export default {
            config: { gain: 2 },
            inputs: ports,
            outputs: { point: struct({ point: number(), calls: number() }) },
            execute({ inputs, config }) {
                ports.other = number();
                if (Object.hasOwn(inputs, "other")) throw Error("mutated port declaration");
                const point = inputs.x === null ? -1 : inputs.x * config.gain;
                return { point: { point, calls: ++calls } };
            }
        }
    "#,
        )
        .await
        .unwrap();
    let empty = Values::new();
    for (x, expected) in [
        (None, json!({"point":-1,"calls":1})),
        (Some(json!(0)), json!({"point":0,"calls":2})),
        (Some(json!(null)), json!({"point":-1,"calls":3})),
        (Some(json!(3)), json!({"point":6,"calls":4})),
    ] {
        let mut inputs = Values::new();
        if let Some(value) = x {
            inputs.insert("x".into(), value);
        }
        assert_eq!(
            engine.execute("scale", &empty, &inputs).unwrap()["point"],
            expected
        );
    }
    let mut plan = engine.compile(&single("scale")).unwrap();
    assert_eq!(
        plan.run().unwrap()["n"]["point"],
        json!({"point":-1,"calls":5})
    );
}

#[tokio::test]
async fn authoring_errors_suggest_a_fix_at_the_offending_field() {
    let mut engine = Engine::new().unwrap();
    for (source, message) in [
        ("output: {}", "Did you mean outputs?"),
        ("excute() {}", "Did you mean execute?"),
        ("outputs: { x: number }", "number()?"),
        ("compute() {}", "unknown node property"),
        ("validate: { typo: number() }", "validate.typo"),
    ] {
        let err = engine
            .register("bad", format!("export default {{ {source} }}"))
            .await
            .unwrap_err();
        assert!(err.to_string().contains(message), "{err}");
    }
    for (kind, body, message) in [
        (
            "missing",
            "outputs: { x: number() }, execute() {}",
            "forget to return",
        ),
        (
            "raw",
            "outputs: { x: number() }, execute: () => 1",
            r#"return {"x": value}"#,
        ),
        (
            "type",
            "outputs: { x: number() }, execute: () => ({ x: 'oops' })",
            "outputs.x",
        ),
    ] {
        engine
            .register(kind, format!("export default {{ {body} }}"))
            .await
            .unwrap();
        let err = engine
            .execute(kind, &Values::new(), &Values::new())
            .unwrap_err();
        assert!(err.to_string().contains(message), "{err}");
    }
}

#[tokio::test]
async fn declarative_checks_validate_defaults_and_overrides_before_ports() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default {
        config: { n: 2, mode: "a", pos: [1,2], enabled: true, gain: 1, name: "Hello" },
        validate: { n: integer({ min: 1, max: 3 }), mode: choice("a", "b"), pos: vector(2) },
        inputs({ config }) { return { value: vector(config.n) }; }
    }"#;
    assert!(
        engine
            .register("bad", source.replace("n: 2", "n: 0"))
            .await
            .is_err()
    );
    engine.register("checked", source).await.unwrap();
    for (key, bad) in [
        ("n", json!(1.5)),
        ("n", json!(4)),
        ("mode", json!("c")),
        ("pos", json!([2])),
        ("pos", json!([1, false])),
        ("enabled", json!(0)),
        ("gain", json!("1")),
        ("name", json!(null)),
    ] {
        let err = engine
            .resolve("checked", &Values::from([(key.into(), bad)]))
            .unwrap_err();
        assert!(err.to_string().contains(&format!("config.{key}")), "{err}");
    }
    let config = Values::from([("n".into(), json!(3)), ("mode".into(), json!("b"))]);
    assert!(engine.resolve("checked", &config).is_ok());
}

#[tokio::test]
async fn preview_alignment_respects_duplicates_and_explicit_anchors() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "preview",
            r#"export default {
        outputs: { a: number(), b: number(), c: number() },
        display: [
            ui.plot(ui.output("a")), ui.plot(ui.output("a")),
            ui.plot(ui.output("b")), ui.ports(ui.text("label"), { output: "b" }),
            ui.row([ui.plot(ui.output("c"))]),
        ]
    }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("preview")).unwrap();
    let displays = live.displays(&["n".into()]).unwrap();
    let widgets = &displays["n"]["widgets"];
    for i in 0..3 {
        assert_eq!(widgets[i]["type"], "plot");
    }
    assert_eq!(widgets[3]["output"], "b");
    assert_eq!(widgets[4]["children"][0]["output"], "c");
}

async fn counted() -> (Engine, Graph) {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.js"),
        std::time::Duration::from_secs(2),
    )
    .unwrap();
    for (kind, source) in [
        (
            "source",
            r#"let asked = 0; export default {
                config:{n:2, die:false}, stateful:true,
                outputs({config}) { asked++; return {v:vector(config.n), asked:number(), runs:number()} },
                execute({config, previous}) {
                    if (config.die) process.exit(3);
                    return {v:Array(config.n).fill(config.n), asked, runs:(previous?.outputs.runs ?? 0) + 1};
                },
                display: () => [ui.output("runs")],
            }"#,
        ),
        (
            "pass",
            r#"let asked = 0; export default {
                stateful:true, inputs:{v:vector()},
                outputs({shapes}) { asked++; return {v:shapes.v, asked:number()} },
                execute: ({inputs}) => ({v:inputs.v, asked}),
                display: ({ports}) => [{type:"text", text:JSON.stringify([ports.v.shape, ports.v.value])}],
            }"#,
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = graph(json!({
        "nodes":[{"id":"a","kind":"source"},{"id":"b","kind":"pass"},{"id":"other","kind":"source"}],
        "connections":[wire("a","v","b","v")]
    }));
    (engine, graph)
}

#[tokio::test]
async fn an_edit_asks_only_for_the_declarations_it_can_change() {
    let (engine, mut g) = counted().await;
    let mut live = engine.live(&g).unwrap();
    let ids = ["a".into(), "b".into(), "other".into()];
    live.refresh(&ids).unwrap();
    let asked = |live: &gemma::LiveGraph| {
        ["a", "b"].map(|id| live.results()[id]["asked"].as_u64().unwrap())
    };
    let first = asked(&live);
    g.nodes[2].config.insert("n".into(), json!(5));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 1, first[1]]);
    assert_eq!(live.results()["other"]["v"], json!([5, 5, 5, 5, 5]));
    assert_eq!(live.results()["other"]["runs"], 1);
    assert_eq!(live.results()["a"]["runs"], 2);

    g.nodes[0].config.insert("n".into(), json!(3));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 2, first[1] + 1]);
    assert_eq!(live.results()["b"]["v"], json!([3, 3, 3]));
    assert_eq!(
        live.interfaces()["b"].outputs["v"],
        Shape::Array {
            length: ArrayLength::Fixed(3),
            items: Box::new(Shape::Number),
            vector: true,
            name: None,
        }
    );

    g.nodes[0].config.insert("n".into(), json!(2));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 2, first[1] + 1]);
}

#[tokio::test]
async fn partial_plans_reach_every_presenter_and_survive_a_crash() {
    let (engine, mut g) = counted().await;
    let mut live = engine.live(&g).unwrap();
    let ids = ["a".into(), "b".into(), "other".into()];
    let mut steady = gemma::Presenter::default();
    let mut rare = gemma::Presenter::default();
    let mut check = |live: &mut gemma::LiveGraph, late: bool| {
        live.step().unwrap();
        let drawn = live.present(&ids, None).unwrap().displays;
        let preview = live.prepare_preview(&ids, None, false)(&mut steady).unwrap();
        assert!(preview.errors.is_empty());
        assert_eq!(preview.displays, drawn);
        if late {
            let preview = live.prepare_preview(&ids, None, false)(&mut rare).unwrap();
            assert_eq!(preview.displays, drawn);
        }
        drawn["b"]["widgets"][0]["text"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    check(&mut live, true);
    for n in [3, 4, 2, 6] {
        g.nodes[0].config.insert("n".into(), json!(n));
        live.update(&g).unwrap();
        let shown = check(&mut live, n == 6);
        assert!(shown.contains(&format!(r#""length":{n}"#)), "{shown}");
    }
    g.nodes.swap(0, 2);
    g.nodes.retain(|node| node.id != "other");
    g.nodes
        .push(serde_json::from_value(json!({"id":"other","kind":"pass"})).unwrap());
    live.update(&g).unwrap();
    check(&mut live, true);

    let a = g.nodes.iter().position(|node| node.id == "a").unwrap();
    g.nodes[a].config.insert("die".into(), json!(true));
    live.update(&g).unwrap();
    assert!(live.step().is_err());
    g.nodes[a].config.insert("die".into(), json!(false));
    live.update(&g).unwrap();
    let shown = check(&mut live, true);
    assert!(shown.contains("[6,6,6,6,6,6]"), "{shown}");
    g.simulation_hz = 60;
    live.update(&g).unwrap();
    check(&mut live, true);
}
