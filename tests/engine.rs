use crate::common::{library_node, refused, wire, wired};
use crate::{patience::until, shown::look};
use gemma::{Connection, Engine, Error, Graph, GraphError, LiveGraph, Node, Shape, Values};
use gemma_shared::Real as _;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

fn graph(data: Value) -> Graph {
    serde_json::from_value(data).unwrap()
}

fn single(kind: &str) -> Graph {
    graph(json!({"nodes":{"n":{"kind":kind}}}))
}

const BLEND: &str = "export default {
    inputs: { color: () => input(optional(color()), null), weights: array(number()) }, outputs: { mixed: color() },
    execute({ color: all }) {
        return { mixed: [0, 1, 2, 3].map(i => Object.values(all).reduce((sum, color) => sum + color[i], 0) / Object.values(all).length) };
    },
}";

fn mixer() -> (Engine, Graph) {
    let graph = graph(json!({"nodes":{
        "blend":{"kind":"blend","inputs":{"color0":"warm.color","color1":"cool.color"}},
        "warm":{"kind":"tint","settings":{"color":[1,0,0,1]}},
        "cool":{"kind":"tint","settings":{"color":[0,0,1,1]}}
    }}));
    let mut engine = Engine::new().unwrap();
    engine.register_at("blend", BLEND, None).unwrap();
    engine
        .register_at("tint", &library_node("tint"), None)
        .unwrap();
    (engine, graph)
}

#[tokio::test]
async fn the_length_of_a_vector_is_a_whole_number() {
    let mut engine = Engine::new().unwrap();
    for length in [
        "-1", "1.5", "NaN", "Infinity", "2 ** 32", "'3'", "'*'", "null",
    ] {
        let source = format!("export default {{ outputs: {{ x: vector({length}) }} }}");
        let err = engine
            .register("invalid", source)
            .await
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("outputs.x: expected a length"),
            "{length}: {err}"
        );
    }
    engine
        .register(
            "empty",
            r#"
        export default {
          outputs: () => ({ x: vector(0) }),
          execute: () => ({ x: [] })
        }"#,
        )
        .await
        .unwrap();
    let spec = engine.resolve("empty", &Values::new()).unwrap();
    assert!(matches!(
        spec.outputs["x"],
        Shape::Vector {
            length: Some(0),
            ..
        }
    ));
    let outputs = engine
        .execute("empty", &Values::new(), &Values::new())
        .unwrap();
    assert_eq!(outputs["x"], json!([]));
}

#[tokio::test]
async fn mix_weights_use_opacity_and_ignore_invisible_colors() {
    let mut engine = Engine::new().unwrap();
    engine.register("mix", library_node("mix")).await.unwrap();
    let config = Values::from([("faders".into(), json!({"color0":3, "color1":1}))]);
    for (left, right, expected) in [
        (
            json!([1, 0, 0, 0]),
            json!([0, 0, 1, 1]),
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
        (
            json!([1, 0, 0, 1]),
            json!([0, 0, 1, 1]),
            json!([0.75, 0, 0.25, 1]),
        ),
    ] {
        let inputs = Values::from([("color0".into(), left), ("color1".into(), right)]);
        let result = engine.execute("mix", &config, &inputs).unwrap();
        assert_eq!(result["mixed"], expected);
    }
}

#[tokio::test]
async fn groups_expand_only_real_wires_and_share_dimension_constraints() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          outputs: () => ({ rgb: vector(3), title: string() }),
          execute: () => ({ rgb: [1,2,3], title: "hello" })
        }"#,
        )
        .await
        .unwrap();
    engine.register("join", r#"
        export default {
          inputs: () => ({ point: () => input(optional(vector()), null), bias: number(), label: () => input(optional(string()), null) }),
          outputs: () => ({ first: Object.values(typeOf("point") ?? {})[0] ?? vector(), keys: array(string()) }),
          execute: given => ({ first: Object.values(given.point)[0], keys: [...Object.keys(given.point), ...Object.keys(given.label), ...Object.keys(given)] })
        }"#).await.unwrap();
    let mut g = graph(json!({"nodes":{
        "s":{"kind":"source"},
        "j":{"kind":"join","inputs":{"point11":"s.rgb","label0":"s.title","point2":"s.rgb"}}
    }}));
    {
        let mut compiled = engine.compile(&g).unwrap();
        let spec = &compiled.interfaces()["j"];
        assert_eq!(spec.groups["point"].members, ["point2", "point11"]);
        assert_eq!(
            spec.outputs["first"],
            compiled.interfaces()["s"].outputs["rgb"]
        );
        let result = compiled.run().unwrap();
        assert_eq!(
            result["j"]["keys"],
            json!(["point2", "point11", "label0", "bias", "point", "label"])
        );
        assert_eq!(result["j"]["first"], json!([1, 2, 3]));
    }
    for malformed in ["point", "point01", "point-1", "point4294967296"] {
        g.connections[0].to.port = malformed.into();
        let spec = engine.check(&g).unwrap().remove("j").unwrap();
        assert!(spec.covers(true, malformed), "{malformed}");
    }
}

#[tokio::test]
async fn open_inputs_round_trip_per_group_and_are_left_free_until_connected() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "pair",
            r#"
        export default {
          inputs: () => ({ left: () => input(optional(number()), null), right: () => input(optional(number()), null), right01: number() }),
          outputs: () => ({ out: number() }),
          execute: (given) => ({ out: Object.values(given).flatMap(row => row && Object.values(row)).filter(x => x === undefined).length })
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({"nodes":{
        "a":{"kind":"pair"},
        "b":{
            "kind":"pair",
            "inputs":{"right2":null,"left10":null,"left3":"a.out","right1":"a.out"}
        }
    }}));
    let saved = serde_json::to_value(&g).unwrap();
    assert_eq!(saved["nodes"]["a"], json!({"kind":"pair"}));
    let mut restored = graph(saved);
    {
        let mut compiled = engine.compile(&restored).unwrap();
        let b = &compiled.interfaces()["b"];
        assert_eq!(b.groups["left"].members, ["left3", "left10"]);
        assert!(b.groups["left"].pinned.iter().eq(["left10"]));
        assert!(b.groups["right"].pinned.iter().eq(["right2"]));
        assert_eq!(compiled.run().unwrap()["b"]["out"], 2);
    }
    for invalid in ["fixed", "left", "right01", "gone2"] {
        restored.nodes[1].open = [invalid.to_string()].into();
        let b = &engine.check(&restored).unwrap()["b"];
        assert!(b.groups.values().all(|group| group.pinned.is_empty()));
    }
}

#[tokio::test]
async fn a_port_with_the_name_of_an_input_of_a_group_is_refused() {
    let mut engine = Engine::new().unwrap();
    let source =
        "export default { inputs: { x: () => input(optional(number()), null), x0: string() } }";
    let error = engine.register("n", source).await.unwrap_err().to_string();
    assert!(error.contains("numbered port name is reserved"), "{error}");
}

#[tokio::test]
async fn config_is_static_and_validated_before_callbacks() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "split",
            r#"
        export default {
          settings: {
            enabled: setting(boolean(), false), count: setting(number({ min: 0, max: 5, step: 1 }), 2),
            label: setting(string(), "name"), mode: setting(choice("xy", "xyz"), "xy"),
          },
          inputs({ enabled }) {
            if (enabled) throw Error("deliberate");
            return { progress: number() };
          },
          outputs: c => Object.fromEntries(Array.from({length:c.count}, (_,i) =>
            [c.label+i, vector(c.mode.length)])),
          execute: () => ({})
        }"#,
        )
        .await
        .unwrap();
    assert_eq!(engine.config("split").unwrap().len(), 4);
    for (name, value, words) in [
        ("progress", json!(0.5), "Progress needs a wire"),
        ("enabled", json!(1), "Enabled needs"),
        ("label", json!(false), "Label needs"),
        ("mode", json!("rgb"), "Mode needs"),
    ] {
        let err = refused(&mut engine, "split", &json!({name: value}));
        assert!(err.contains(words), "{err}");
    }
    let on = Values::from([("enabled".into(), json!(true))]);
    let err = engine.resolve("split", &on).unwrap_err().to_string();
    assert!(err.contains("deliberate"), "{err}");
    for (count, held) in [(-1.0, 0), (1.5, 1), (6.0, 5)] {
        let config = Values::from([("count".into(), json!(count))]);
        let ports = engine.resolve("split", &config).unwrap();
        assert_eq!(ports.outputs.len(), held);
    }
    let still = "export default { settings: { count: setting(number(), 2) }, outputs: {}, execute: () => ({}) }";
    engine.register("still", still).await.unwrap();
    let other = Values::from([("other".into(), json!(0))]);
    let spec = engine.resolve("still", &other).unwrap();
    assert!(spec.unused.contains("other"));
    for count in [0, 1, 4] {
        let ports = engine
            .resolve(
                "split",
                &Values::from([
                    ("count".into(), json!(count)),
                    ("mode".into(), json!("xyz")),
                ]),
            )
            .unwrap();
        assert_eq!(ports.outputs.len(), count);
        if count > 0 {
            assert_eq!(ports.outputs["name0"], Shape::vector(Some(3), None));
        }
    }
    let ports = engine.resolve("split", &Values::new()).unwrap();
    assert_eq!(ports.outputs.len(), 2);
}

#[tokio::test]
async fn rejects_malformed_definitions_and_shapes() {
    let mut engine = Engine::new().unwrap();
    for source in [
        "export default {",
        "export default {inputs: null}",
        "export default {settings(){}, inputs() {}, outputs() {}, execute(){}}",
        "export default {get settings(){return {}}, inputs() {}, outputs() {}, execute(){}}",
        "export default {execute: 1}",
        "export default {settings: { x: setting(any(), {type:'number',default:NaN}) }, inputs() {}, outputs() {}, execute(){}}",
        "export default {settings: { x: setting(number(), 1) }, inputs() {}, outputs() {}, execute(){}}",
        r#"export default {settings: { x: setting(number(), 1, "", { check(x) { if (x > 0) throw "no"; } }) } }"#,
        "export default {display: {}, inputs() {}, outputs() {}, execute(){}}",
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
        "null",
        "{...array(number()),length:-1}",
        "{...array(number()),length:'3'}",
        "{type:'array',items:'bogus'}",
        "{type:'struct',fields:{p:42}}",
        "{type:'vector'}",
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("malformed{i}");
        engine
            .register(
                &kind,
                format!("export default {{outputs: () => ({{p:{shape}}}), execute(){{}}}}"),
            )
            .await
            .unwrap();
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
    engine.register("pass", "export default {inputs: () => ({ i:string() }), outputs: () => ({o:string()}), execute(){throw Error('must not run')}}").await.unwrap();
    let check = |engine: &mut Engine, wires: Vec<Connection>| {
        engine.check(&wired(
            json!({"x":{"kind":"pass"},"y":{"kind":"pass"}}),
            wires,
        ))
    };
    let xy = wire(["x", "o", "y", "i"]);
    check(&mut engine, vec![xy.clone()]).unwrap();
    assert!(matches!(
        check(&mut engine, vec![xy.clone(), xy]),
        Err(Error::Graph(GraphError::DuplicateInput(_)))
    ));
    assert!(matches!(
        check(&mut engine, vec![wire(["x", "o", "z", "i"])]),
        Err(Error::Graph(GraphError::UnknownNode(_)))
    ));
    let lost = check(&mut engine, vec![wire(["x", "no", "y", "i"])]).unwrap();
    assert!(lost["x"].gone.contains("no"));
    let lost = check(&mut engine, vec![wire(["x", "o", "y", "no"])]).unwrap();
    assert!(lost["y"].unused.contains("no"));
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
    engine
        .register(
            "source",
            r#"
        let runs = 0, resolutions = 0;
        export default {
          outputs() {
            if (++resolutions !== 1) throw Error("resolved again");
            return {frame:struct({ active: boolean(), pixels: array(vector(2), 1) })};
          },
          execute() { performance.now(); return {frame:{active:true,pixels:[[++runs,2]]}}; }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"
        const shape = struct({ pixels: array(vector(2), 1), active: boolean() });
        export default {
          inputs: () => ({ a:shape, b:shape }), outputs: () => ({}),
          execute({ a, b }) {
            if (!Object.isFrozen(a.pixels[0]) || a !== b || !b.active) throw Error("bad input");
            return {};
          }
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({"nodes":{
        "left":{"kind":"sink","inputs":{"a":"s.frame","b":"s.frame"}},
        "right":{"kind":"sink","inputs":{"a":"s.frame","b":"s.frame"}},
        "s":{"kind":"source"}
    }}));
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
          outputs: () => ({x:number(), unused:struct({ position: vector(2) })}),
          execute() { performance.now(); return {x:++tick, unused:{position:[0,tick === 2 ? "oops" : 1]}}; }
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
          inputs: () => ({ x:number() }), outputs: () => ({count:number()}),
          execute:({ x })=>({count:++count})
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({"nodes":{
        "producer":{"kind":"source"},
        "consumer":{"kind":"count","inputs":{"x":"producer.x"}}
    }}));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["consumer"]["count"], 1);
    let err = plan.run().unwrap_err().to_string();
    assert!(
        err.contains("producer: outputs.unused.position[1]: expected number"),
        "{err}"
    );
    assert_eq!(plan.run().unwrap()["consumer"]["count"], 2);
}

#[tokio::test]
async fn rejects_missing_extra_and_non_json_outputs_even_without_wires() {
    let mut engine = Engine::new().unwrap();
    for (i, (result, message)) in [
        ("{p:[1,2]}", "expected length 1"),
        ("{p:Array(1)}", "missing array item"),
        ("{p:[NaN]}", "expected number"),
        ("{p:[Infinity]}", "expected number"),
        ("{p:[undefined]}", "expected number"),
        (
            "Promise.resolve({p:[]})",
            "execute gave back a promise. Write async in front of it.",
        ),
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
              outputs: () => ({{p:vector(1)}}),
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
        assert!(err.contains("n: ") && err.contains(message), "{err}");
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
          outputs: () => ({}),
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
    assert!(err.contains("n: render failed"), "{err}");
}

#[tokio::test]
async fn individual_nodes_trust_inputs_and_check_outputs() {
    let (mut engine, _) = mixer();
    let config = Values::new();
    let mut inputs = Values::from([
        ("color0".into(), json!([0, 1, 0])),
        ("color1".into(), json!([1, 1, 0, 1])),
    ]);
    assert_eq!(
        engine.execute("blend", &config, &inputs).unwrap()["mixed"],
        json!([0.5, 1, 0, 1])
    );
    inputs.insert("color1".into(), json!([0, "wrong", 0, 1]));
    let error = engine
        .execute("blend", &config, &inputs)
        .unwrap_err()
        .to_string();
    assert!(error.contains("outputs.mixed[1]"), "{error}");
    engine
        .register(
            "wrong",
            r#"
        export default {
          outputs: () => ({tag:string()}),
          execute: () => ({tag:true})
        }"#,
        )
        .await
        .unwrap();
    let error = engine
        .execute("wrong", &Values::new(), &Values::new())
        .unwrap_err()
        .to_string();
    assert!(error.contains("outputs.tag"), "{error}");
}

#[tokio::test]
async fn ports_keep_declaration_order_independent_of_connection_order() {
    let (mut engine, mut graph) = mixer();
    let mut many = graph.clone();
    many.connections = (0..12)
        .rev()
        .map(|i| wire(["cool", "color", "blend", &format!("color{i}")]))
        .collect();
    let checked = engine.check(&many).unwrap();
    let expected: Vec<_> = (0..12).map(|i| format!("color{i}")).collect();
    assert!(
        checked["blend"]
            .inputs
            .keys()
            .cloned()
            .eq(expected.iter().cloned().chain(["weights".into()]))
    );

    engine
        .register(
            "ordered",
            r#"
        const ink = color();
        export default {
          settings: { z: setting(string(), "z"), a: setting(string(), "a") },
          inputs: () => ({ second:ink, first:ink }),
          outputs: () => ({order:string()}),
          execute:(given)=>({order:Object.keys(given).join(",")})
        }"#,
        )
        .await
        .unwrap();
    graph.nodes[0].kind = "ordered".into();
    graph.nodes[0].config.clear();
    graph.connections[0].to.port = "first".into();
    graph.connections[1].to.port = "second".into();
    let mut plan = engine.compile(&graph).unwrap();
    assert_eq!(plan.run().unwrap()["blend"]["order"], "z,a,second,first");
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
          outputs: () => ({ samples: vector() }),
          execute() { performance.now(); return { samples: frames.shift() }; }
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "double",
            r#"
        const vector = array(number());
        export default {
          inputs: () => ({ samples: vector }),
          outputs: () => ({ result: vector }),
          execute: ({ samples }) => ({ result: samples.map(x => x * 2) })
        }"#,
        )
        .await
        .unwrap();

    let bad = Values::from([("samples".into(), json!([1, false]))]);
    assert_eq!(
        engine.execute("double", &Values::new(), &bad).unwrap()["result"],
        json!([2, 0])
    );

    let g = graph(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"double","inputs":{"samples":"a.samples"}}
    }}));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(
        plan.interfaces()["a"].outputs["samples"],
        Shape::vector(None, None)
    );
    for expected in [json!([]), json!([2, 4, 6]), json!([8])] {
        assert_eq!(plan.run().unwrap()["b"]["result"], expected);
    }
    for message in [
        "a: outputs.samples[1]: expected number",
        "a: outputs.samples[0]: missing array item",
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
        const shape = ({ variable, dimensions }) => (struct({ points: array(vector(dimensions), variable ? undefined : 2) }));
        export default {
          settings: { variable: setting(boolean(), false), dimensions: setting(number(), 2) },
          outputs: c => ({ data: shape(c) }),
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
          settings: { variable: setting(boolean(), true) },
          inputs: ({ variable }) => ({
            data: struct({ points: array(vector(2), variable ? undefined : 2) }),
          }),
          outputs: () => ({ count: number() }),
          execute: ({ data }) => ({ count: data.points.length })
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({"nodes":{
        "a":{"kind":"points"},
        "b":{"kind":"count","inputs":{"data":"a.data"}}
    }}));
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["b"]["count"], 2);
    g.nodes[0].config.insert("dimensions".into(), json!(3));
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    g.nodes[0].config = Values::from([("variable".into(), json!(true))]).into();
    g.nodes[1].config.insert("variable".into(), json!(false));
    assert!(matches!(
        engine.compile(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
}

#[tokio::test]
async fn input_shapes_propagate_through_a_graph_before_execution() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    engine
        .register(
            "pass",
            r#"
        export default {
          inputs: () => ({ x: array(number()) }),
          outputs() {
            const x = typeOf("x");
            if (x && !Object.isFrozen(x)) throw Error("mutable input shape");
            return { y: x };
          },
          execute: ({ x }) => ({ y: x })
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"
        export default {
          inputs: () => ({ x: array(color(), 2) }),
          outputs: () => ({}),
          execute: () => ({})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "red",
            "export default { outputs: { color: color() }, execute: () => ({ color: [1, 0, 0, 1] }) }",
        )
        .await
        .unwrap();
    let mut g = graph(json!({"nodes":{
        "end":{"kind":"sink"},
        "r":{"kind":"repeat","inputs":{"list":"p.y"}},
        "p":{"kind":"pass"},
        "c":{"kind":"red"}
    }}));
    let open = engine.check(&g).unwrap();
    assert_eq!(open["p"].outputs["y"], Shape::Any);
    g.connections.push(wire(["c", "color", "p", "x"]));
    g.connections.push(wire(["r", "repeated", "end", "x"]));
    let checked = engine.check(&g).unwrap();
    assert_eq!(checked["p"].inputs["x"], open["p"].inputs["x"]);
    assert_eq!(checked["p"].outputs["y"], checked["c"].outputs["color"]);
    assert_eq!(checked["r"].outputs["repeated"], checked["end"].inputs["x"]);
    {
        let mut plan = engine.compile(&g).unwrap();
        assert_eq!(plan.interfaces(), &checked);
        assert_eq!(
            plan.run().unwrap()["r"]["repeated"],
            json!([[1, 0, 0, 1], [1, 0, 0, 1]])
        );
    }
    g.nodes[1].config.insert("count".into(), json!(3));
    assert!(
        matches!(engine.check(&g), Err(Error::Graph(GraphError::Mismatch{from,to,..}))
        if from.to_string() == "r.repeated" && to.to_string() == "end.x")
    );
}

#[tokio::test]
async fn a_late_picture_is_no_fault_and_its_node_runs_again_when_it_has_come() {
    let mut engine = Engine::new().unwrap();
    let source = "import { screen, plate } from '@gemma/ui'; let tries = 0;
        export default { outputs: { tries: number() },
            execute() {
                const { card } = globalThis[Symbol.for('gemma.media')];
                if (tries++ < 9) throw card.trouble('late');
                return { tries };
            },
            display: (_, {tries}) => plate(screen(tries === null ? null : 'here', {width:480, height:100})),
        };";
    engine.register("shy", source).await.unwrap();
    let mut live = engine.live(&single("shy")).unwrap();
    let ids = ["n".to_owned()];
    let mut cards = vec![];
    while live.results().get("n").is_none_or(|n| n["tries"].is_null()) {
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        let mut frame = look(&mut live, &ids, None);
        cards.push(frame.displays.remove("n").unwrap());
    }
    assert_eq!(live.results()["n"]["tries"], 10);
    let last = cards.pop().unwrap()["card"].to_string();
    assert!(cards.len() > 4 && last.contains("here"), "{last}");
    for card in cards {
        let words = card["card"].to_string();
        assert!(
            card["error"].is_null() && card["busy"] == true && words.contains("still at work"),
            "{card}"
        );
    }
}

const CLOCK: &str = "export default { outputs: { n: number(), on: boolean() },
    execute() { const n = globalThis.now = Math.round(performance.now() / 100); return { n, on: n === 3 }; } }";
const COUNT: &str = "export default { inputs: { a: number(), b: number() },
    outputs: { a: number(), b: number(), runs: number() },
    execute: ({ a, b }, { runs = 0 }) => ({ a, b, runs: runs + 1 }) }";

async fn late_node(execute: &str) -> LiveGraph {
    let shy = format!(
        "let tries = 0;
        export default {{ inputs: {{ n: number(), on: boolean() }},
        outputs: {{ n: number(), hits: number(), runs: number() }},
        execute({{ n, on }}, {{ hits = 0, runs = 0 }}) {{
            const {{ card }} = globalThis[Symbol.for('gemma.media')];
            {execute}
            return {{ n, hits: hits + Number(on), runs: runs + 1 }};
        }} }}"
    );
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [("clock", CLOCK), ("shy", &shy), ("count", COUNT)] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = graph(json!({
        "ticks": 10,
        "nodes": {
            "clock": {"kind":"clock"},
            "shy": {"kind":"shy","inputs":{"n":"clock.n","on":"clock.on"}},
            "count": {"kind":"count","inputs":{"a":"shy.n","b":"clock.n"}}
        }
    }));
    engine.live(&graph).unwrap()
}

#[tokio::test]
async fn a_run_that_the_card_keeps_waiting_never_happened_and_all_others_go_on() {
    let mut live = late_node("if (n > 1 && globalThis.now < 5) throw card.trouble('late');").await;
    let ids = ["shy", "count"].map(String::from);
    let shown = [[0, 0], [1, 0], [1, 0], [1, 0], [1, 0], [5, 0], [6, 0]];
    for (tick, [n, hits]) in shown.into_iter().enumerate() {
        let time = Duration::from_millis(100 * tick as u64);
        live.advance_to(time, 1).unwrap();
        live.refresh_at(&ids, time).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let runs = if tick < 2 { tick + 1 } else { 2.max(tick - 2) };
        let results = json!(live.results());
        assert_eq!(
            results["shy"],
            json!({"n": n, "hits": hits, "runs": runs}),
            "{tick}"
        );
        assert_eq!(
            results["count"],
            json!({"a": n, "b": tick, "runs": tick + 1})
        );
    }
}

#[tokio::test]
async fn what_the_card_has_proven_for_a_list_stays_known_whatever_was_there_before() {
    let source = "const proofs = new Map();
        export default { inputs: { from: number(), count: number() }, outputs: { count: number() }, execute({ from, count }) {
            const { card } = globalThis[Symbol.for('gemma.media')];
            setImmediate(() => Bun.gc(true));
            for (let i = from; i < from + count; i++) {
                const known = proofs.get(i)?.deref(), proof = known ?? { i };
                card.needs(proof);
                proofs.set(i, new WeakRef(proof));
                if (!known) throw card.trouble('late');
            }
            return { count };
        } }";
    let mut engine = Engine::new().unwrap();
    engine.register("list", source).await.unwrap();
    let pair = "export default { settings: { from: setting(number(), 0), count: setting(number(), 0) }, outputs: { from: number(), count: number() },
        execute: ({ from, count }) => ({ from, count }) }";
    engine.register("pair", pair).await.unwrap();
    let list = |from: u32, count: u32| {
        let settings = json!({"from": from, "count": count});
        graph(json!({
            "nodes": {
                "pair": {"kind": "pair", "settings": settings},
                "n": {"kind": "list", "inputs": {"from": "pair.from", "count": "pair.count"}}
            }
        }))
    };
    let mut live = engine.live(&list(0, 0)).unwrap();
    let ids = ["n".to_owned()];
    for (from, count) in [(0, 40), (100, 20)] {
        live.update(&list(from, count)).unwrap();
        for _ in 0..=count {
            live.refresh(&ids).unwrap();
        }
        assert_eq!(live.results()["n"]["count"], count);
    }
}

#[tokio::test]
async fn what_the_card_has_proven_for_pictures_that_a_node_reads_stays_known_too() {
    let many = "const proofs = new Map();
        export default { outputs: { images: array(texture()) }, execute() {
            performance.now();
            const { card } = globalThis[Symbol.for('gemma.media')];
            setImmediate(() => Bun.gc(true));
            const numbers = i => () => {
                const known = proofs.get(i)?.deref(), proof = known ?? { i };
                card.needs(proof);
                proofs.set(i, new WeakRef(proof));
                if (!known) throw card.trouble('late');
                return new Uint8Array(4);
            };
            return { images: Array.from({ length: 20 }, (_, i) => ({ width: 1, height: 1, data: numbers(i) })) };
        } }";
    let read = "export default { inputs: { images: array(texture()) }, outputs: { bytes: number() },
        execute: ({ images }) => ({ bytes: images.reduce((sum, { data }) => sum + data.length, 0) }) }";
    let mut engine = Engine::new().unwrap();
    engine.register("many", many).await.unwrap();
    engine.register("read", read).await.unwrap();
    let graph = graph(json!({
        "ticks": 10,
        "nodes": {
            "many": {"kind": "many"},
            "read": {"kind": "read", "inputs": {"images": "many.images"}}
        }
    }));
    let (mut live, ids) = (engine.live(&graph).unwrap(), ["read".to_owned()]);
    for tick in 0..=20 {
        let time = Duration::from_millis(100 * tick);
        live.advance_to(time, 1).unwrap();
        live.refresh_at(&ids, time).unwrap();
    }
    assert_eq!(live.results()["read"]["bytes"], 80);
}

#[tokio::test]
async fn a_step_with_a_late_node_leaves_no_trace_until_it_is_whole() {
    let mut live = late_node("if (n === 1 && ++tries < 3) throw card.trouble('late');").await;
    assert_eq!(live.step().unwrap().tick, Some(0));
    for _ in 0..2 {
        assert!(matches!(live.step(), Err(Error::Late(why)) if why.contains("still at work")));
    }
    assert_eq!(live.step().unwrap().tick, Some(1));
    let ids = ["shy", "count"].map(String::from);
    live.refresh_at(&ids, Duration::from_millis(100)).unwrap();
    assert_eq!(
        json!(live.results()),
        json!({"shy": {"n": 1, "hits": 0, "runs": 2}, "count": {"a": 1, "b": 1, "runs": 2}})
    );
}
#[tokio::test]
async fn every_picture_fits_every_picture_port_and_reads_in_every_format() {
    let mut engine = Engine::new().unwrap();
    let make = "export default {
        outputs: { list: array(texture()) },
        execute: () => ({ list: Object.entries({ rgba8: [255, 128, 0, 51], rgba16f: [2, 0.25, -1, 1], r8: [51], r32f: [0.25], rg32f: [0.25, -3] })
            .map(([format, samples]) => ({ width: 1, height: 1, data: (format === 'rgba16f' ? Float16Array : format.endsWith('32f') ? Float32Array : Uint8Array).from(samples) })) }),
    }";
    let read = "const show = image => Object.entries({ rgba8: Uint8Array, rgba16f: Float16Array, r8: Uint8Array, r32f: Float32Array, rg32f: Float32Array })
        .map(([format, List]) => {
            const list = globalThis[Symbol.for('gemma.media')].pixelsAs(image, format);
            return list.constructor === List && Array.from(list, n => Math.round(1000 * n) / 1000).join();
        }).join(' ');
    export default {
        inputs: { image: texture() }, outputs: { text: string() },
        execute: ({ image }) => ({ text: show(image) }),
        display: () => gp.text(all()[0].image.map(one => {
            const data = glance(one)?.data ?? [];
            return data.constructor.name + ' ' + Array.from(data, n => Math.round(1000 * n) / 1000).join();
        }).join(' ')),
    }";
    engine.register("make", make).await.unwrap();
    engine.register("read", read).await.unwrap();
    let mut live = engine
        .live(&graph(json!({"nodes":{
            "make":{"kind":"make"},
            "read":{"kind":"read","inputs":{"image":"make.list"}}
        }})))
        .unwrap();
    live.step().unwrap();
    live.refresh(&["read".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(
        live.results()["read"]["text"],
        json!([
            "255,128,0,51 0.2,0.043,0,0.2 33 0.128 1,0.216",
            "255,137,0,255 2,0.25,-1,1 193 0.756 2,0.25",
            "124,124,124,255 0.2,0.2,0.2,1 51 0.2 0.2,0.2",
            "137,137,137,255 0.25,0.25,0.25,1 64 0.25 0.25,0.25",
            "137,0,0,255 0.25,-3,0,1 255 3.01 0.25,-3",
        ])
    );
    let frame = look(&mut live, &["read".into()], None);
    let card = frame.displays["read"].to_string();
    let small = "Uint8Array 255,128,0,51 Uint8Array 255,137,0,255 Uint8Array 51 Float32Array 0.25 Float32Array 0.25,-3";
    assert!(card.contains(small), "{card}");
}

#[tokio::test]
async fn a_checked_value_passes_through_a_node_without_a_copy() {
    let mut engine = Engine::new().unwrap();
    let list = "import { literal } from '@gemma/core/internal.ts'; const list = id => array(struct({ id, at: vector(2) }));";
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
                settings: { edit: setting(string(), 'none') },
                inputs: { list: list(string()) },
                outputs: ({ edit }) => ({ list: list(edit === 'narrow' ? literal('a') : string()) }),
                execute: ({ list, edit }) => ({ list: edits[edit](list) }),
            }",
        ),
        (
            "compare",
            "import { equalValues } from '@gemma/core/internal.ts';
            export default {
                inputs: { a: list(string()), b: list(string()) },
                outputs: { list: boolean(), items: boolean(), frozen: boolean() },
                execute: ({ a, b }) => ({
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
        let g = graph(json!({"nodes":{
            "s":{"kind":"source"},
            "p":{"kind":"pass","inputs":{"list":"s.list"},"settings":{"edit":edit}},
            "c":{"kind":"compare","inputs":{"a":"s.list","b":"p.list"}}
        }}));
        engine.compile(&g)?.run()
    };
    for (edit, same) in [("none", true), ("turned", false)] {
        assert_eq!(
            json!(run(edit).unwrap()["c"]),
            json!({"list": same, "items": true, "frozen": true})
        );
    }
    for (edit, message) in [
        ("id", "p: outputs.list[2].id: expected string, got 3"),
        ("length", "p: outputs.list[1].at: expected length 2, got 3"),
        ("missing", "p: outputs.list[1]: missing at"),
        ("narrow", "p: outputs.list[1].id: expected literal \"a\""),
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
                settings: { edit: setting(string(), 'none'), length: setting(number(), 0) },
                inputs: { list: vector() },
                outputs: ({ edit, length }) => ({ list: array(edit === 'words' ? string() : number(), length || undefined) }),
                execute: ({ list, edit }) => ({ list: edits[edit](list) }),
            }",
        ),
        (
            "compare",
            "import { equalValues } from '@gemma/core/internal.ts';
            export default {
                inputs: { a: vector(), b: union(any(), array(any())) },
                outputs: { same: boolean(), equal: boolean() },
                execute: ({ a, b }) => ({
                    same: a === b, equal: a.length === b.length && a.every((n, i) => n === b[i]),
                }),
            }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let mut run = |edit: &str, length: u32| {
        let g = graph(json!({"nodes":{
            "s":{"kind":"source"},
            "c":{"kind":"compare","inputs":{"a":"s.list","b":"p.list"}},
            "p":{
                "kind":"pass",
                "inputs":{"list":"s.list"},
                "settings":{"edit":edit,"length":length}
            }
        }}));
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
        ("write", 0, "readonly"),
    ] {
        let error = run(edit, length).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
    let late = "export default {
        inputs: { list: vector() }, outputs: { last: number() },
        execute({ list }) {
            if (Math.round(performance.now() / 1000 / delta()) === 5) list[900] = -1;
            return { last: list[900] };
        },
    }";
    engine.register("late", late).await.unwrap();
    let g = graph(
        json!({"nodes":{"s":{"kind":"source"},"l":{"kind":"late","inputs":{"list":"s.list"}}}}),
    );
    let mut live = engine.live(&g).unwrap();
    let found: Vec<bool> = (0..30)
        .map(|tick| {
            let time = std::time::Duration::from_secs_f64(f64::from(tick) / 120. + 1e-6);
            live.advance_to(time, 1).unwrap();
            live.refresh_at(&["l".into()], time).unwrap();
            let error = live.errors().get("l");
            error.is_some_and(|error| error.contains("readonly"))
        })
        .collect();
    let caught = found.iter().position(|&found| found);
    assert_eq!(caught, Some(5), "{found:?}");
    assert_eq!(found.iter().filter(|&&found| found).count(), 1);
}

#[tokio::test]
async fn spreading_points_preserves_unchanged_columns() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default {
                settings: { length: setting(number(), 0), sparse: setting(boolean(), false) }, outputs: { list: array(struct({ position: vector(3), size: optional(number()), id: string() })) },
                execute: ({ length, sparse }) => ({ list: Array.from({ length }, (_, i) =>
                    ({ position: [i, 0, -i], ...!(sparse && i % 2) && { size: i / 4 }, id: 'p' + i })) }),
            }",
        ),
        (
            "move",
            r#"export default {
                inputs: { list: points({ position: vector(3) }) }, outputs: () => ({ list: typeOf("list") }),
                execute({ list }) {
                    const position = list.position.slice();
                    for (let i = 0; i < position.length; i += 3) position[i] += 1;
                    return { list: { ...list, position } };
                },
            }"#,
        ),
        (
            "compare",
            "import { equalValues } from '@gemma/core/internal.ts';
            export default {
                inputs: { a: points({ position: vector(3), size: optional(number()) }), b: points({ position: vector(3) }) },
                outputs: { same: any() },
                execute: ({ a, b }) => ({ same: Object.keys(a).filter(name => name !== 'length' && equalValues(a[name], b[name])) }),
            }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    for (length, sparse) in [(3, false), (1000, false), (1000, true)] {
        let config = json!({"length": length, "sparse": sparse});
        let g = graph(json!({"nodes":{
            "s":{"kind":"source","settings":config},
            "m":{"kind":"move","inputs":{"list":"s.list"}},
            "n":{"kind":"move","inputs":{"list":"m.list"}},
            "c":{"kind":"compare","inputs":{"a":"m.list","b":"n.list"}}
        }}));
        let found = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(found["c"]["same"], json!(["size", "id"]));
        let (mut given, moved) = (json!(found["s"]["list"]), json!(found["n"]["list"]));
        for item in given.as_array_mut().unwrap() {
            item["position"][0] = json!(item["position"][0].as_f64().unwrap() + 2.0);
        }
        assert_eq!(moved.as_array().unwrap().len(), length);
        assert_eq!(moved[1]["size"], given[1]["size"]);
        assert_eq!(
            moved[2]["position"].to_string(),
            json!([4, 0, -2]).to_string()
        );
    }
}

#[tokio::test]
async fn points_travel_inside_a_struct() {
    let mut engine = Engine::new().unwrap();
    let kinds = "const dots = struct({ dots: points({ position: vector(3) }) });";
    let source = "export default { outputs: { thing: dots }, execute: () => ({ thing: {
        dots: { length: 1000, position: Float64Array.from({ length: 3000 }, (_, i) => i) },
    } }) }";
    let reader = "export default { inputs: { thing: dots }, outputs: { sum: number(), length: number() },
        execute: ({ thing: { dots } }) => ({ length: dots.length, sum: dots.position.reduce((a, b) => a + b) }) }";
    for (kind, code) in [("source", source), ("reader", reader)] {
        engine
            .register(kind, format!("{kinds}{code}"))
            .await
            .unwrap();
    }
    let g = graph(json!({"nodes":{
        "s":{"kind":"source"},
        "r":{"kind":"reader","inputs":{"thing":"s.thing"}}
    }}));
    let found = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(json!(found["r"]), json!({"length": 1000, "sum": 4498500}));
}

#[tokio::test]
async fn a_wrong_item_is_named_in_a_list_of_any_length() {
    let mut engine = Engine::new().unwrap();
    let source = "export default {
            settings: { length: setting(number(), 0), tuple: setting(boolean(), false) },
            outputs: ({ length, tuple: fixed }) => ({ list: vector(fixed ? length : undefined) }),
            execute({ length }) {
                const list = Array.from({ length }, (_, i) => i);
                delete list[2];
                return { list };
            },
        }";
    engine.register("source", source).await.unwrap();
    for (length, tuple) in [(3, false), (3, true), (1000, false)] {
        let config = json!({"length": length, "tuple": tuple});
        let g = graph(json!({"nodes":{"s":{"kind":"source","settings":config}}}));
        let error = engine.compile(&g).unwrap().run().unwrap_err().to_string();
        assert!(
            error.contains("list[2]: missing array item"),
            "{config}: {error}"
        );
    }
    let source = "import { literal } from '@gemma/core/internal.ts';
        const round = { id: 5, tags: [] };
        round.deep = round;
        const kinds = {
            gappy: [struct({ id: number(), hue: optional(vector(3)) }), i => i % 2 ? { id: i } : { id: i, hue: [i, 0, 1] },
                { id: NaN }, { id: 5, hue: [1, 2] }, { id: 5, more: ':2' }, { hue: [1, 2, 3] }, null],
            open: [struct({ id: number(), hue: optional(vector(3)) }), i => ({ id: i, hue: i % 2 ? undefined : [i, 0, 1] })],
            nullable: [struct({ at: union(vector(2), literal(null)), kind: union(literal('dot'), literal('line')) }), i => ({ at: i % 2 ? null : [i, 1], kind: 'dot' }),
                { at: 'x', kind: 'dot' }, { at: null, kind: 'box' }, { at: [1, Infinity], kind: 'line' }],
            nested: [struct({ place: struct({ x: number() }), tags: array(string()) }), i => ({ place: { x: i }, tags: Array(i % 3).fill('a') }),
                { place: { x: 1, y: 2 }, tags: [] }, { place: { x: 1 }, tags: ['a', 1] }, { place: new Map(), tags: [] }],
            loose: [any(), i => ({ id: i, tags: Array(i % 3).fill('a'), deep: [{ i }] }),
                { id: 5, tags: [NaN], deep: [] }, { id: () => 1, tags: [], deep: [] }, undefined, round],
        };
        export default {
            settings: { kind: setting(string(), 'gappy'), count: setting(number(), 0), wrong: setting(number(), 0) },
            outputs: ({ kind }) => ({ list: array(kinds[kind][0]) }),
            execute: ({ kind, count, wrong }) => {
                const [, item, ...others] = kinds[kind], list = Array.from({ length: count }, (_, i) => item(i));
                if (wrong) list[5] = others[wrong - 1];
                return { list };
            },
        }";
    let kinds = source.split_once("export default").unwrap().0;
    let each = format!(
        "{kinds} export default {{
            settings: {{ kind: setting(string(), 'gappy'), wrong: setting(number(), 0) }}, inputs: {{ i: number() }},
            outputs: ({{ kind }}) => ({{ item: kinds[kind][0] }}),
            execute({{ i, kind, wrong }}) {{
                const [, item, ...others] = kinds[kind];
                return {{ item: wrong && i === 5 ? others[wrong - 1] : item(i) }};
            }},
        }}"
    );
    engine.register("each", each).await.unwrap();
    let count = "export default { settings: { count: setting(number(), 0) }, outputs: { list: array(number()) },
        execute: ({ count }) => ({ list: Array.from({ length: count }, (_, i) => i) }) }";
    engine.register("count", count).await.unwrap();
    engine.register("kinds", source).await.unwrap();
    for (kind, faults) in [
        ("gappy", 5),
        ("open", 0),
        ("nullable", 3),
        ("nested", 3),
        ("loose", 4),
    ] {
        for (wrong, each) in (0..=faults).flat_map(|wrong| [(wrong, false), (wrong, true)]) {
            let mut run = |count: usize| {
                let config = json!({"kind": kind, "count": count, "wrong": wrong});
                let g = if each {
                    json!({"nodes":{
                        "c":{"kind":"count","settings":{"count":count}},
                        "s":{
                            "kind":"each",
                            "inputs":{"i":"c.list"},
                            "settings":{"kind":kind,"wrong":wrong}
                        }
                    }})
                } else {
                    json!({"nodes":{"s":{"kind":"kinds","settings":config}}})
                };
                let found = engine.compile(&graph(g)).unwrap().run();
                let port = ["list", "item"][usize::from(each)];
                found
                    .map(|found| json!(found)["s"][port].as_array().unwrap()[..10].to_vec())
                    .map_err(|error| error.to_string())
            };
            let short = run(10);
            let more = [("gappy", 3), ("nested", 1)].contains(&(kind, wrong));
            match &short {
                Ok(list) if more => match kind {
                    "gappy" => assert_eq!(list[5]["more"], ":2"),
                    _ => assert_eq!(list[5]["place"]["y"], 2),
                },
                Ok(list) => {
                    let gap = each || (kind, wrong) == ("gappy", 5);
                    assert!(wrong == 0 || gap && list[5].is_null(), "{kind} {wrong}");
                }
                Err(error) => {
                    let named = error.contains("list[5]") || error.contains("Item 5");
                    assert!(wrong > 0 && named, "{kind} {wrong}: {error}");
                }
            }
            for count in [80, 1000] {
                assert_eq!(run(count), short, "{count} times {kind} {wrong}");
            }
        }
    }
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
          settings: { value: setting(number(), 0) },
          outputs: () => ({out: number(), calls: number()}),
          execute: ({ value }) => ({out: value, calls: ++calls})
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
          inputs: () => ({ x: number() }),
          outputs: () => ({out: number(), calls: number()}),
          execute: ({ x }) => ({out: x, calls: ++calls})
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"source"},
        "c":{"kind":"consumer","inputs":{"x":"a.out"}}
    }}));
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
    live.update(&g).unwrap();
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["c"]["calls"], 4);
}

#[tokio::test]
async fn edits_of_a_sleeping_graph_run_only_what_they_change() {
    let mut engine = Engine::new().unwrap();
    for kind in ["source", "consumer"] {
        let source = r#"let calls = 0;
            export default {
                settings: { value: setting(number(), 1) }, inputs: { x: number() },
                outputs: { out: number(), report: string() },
                execute({ x, value }) {
                    const out = value + (x ?? 0);
                    return { out, report: out + " after " + ++calls };
                },
            }"#;
        engine.register(kind, source).await.unwrap();
    }
    let mut g = graph(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"consumer","inputs":{"x":"a.out"}},
        "other":{"kind":"source"}
    }}));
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
        let frame = look(&mut live, &ids, Some(&report));
        assert_eq!(frame.sample.unwrap(), format!("“{expected}”"));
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
          outputs: () => ({fixed: vector(1), tick: vector(1), timing: vector(2)}),
          execute(given) {
            let wrote = false;
            try { given.more = 1; wrote = true; } catch {}
            if (wrote) throw Error("mutable inputs");
            return {fixed: [7], tick: [++calls], timing: [performance.now(), performance.now()]};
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
          inputs: () => ({ x: vector(1) }),
          outputs: () => ({calls: number(), x: number()}),
          execute: ({ x }) => ({calls: ++calls, x: x[0]})
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "ticks":1000,
        "nodes":{
            "t":{"kind":"clock"},
            "other":{"kind":"clock"},
            "fixed":{"kind":"read","inputs":{"x":"t.fixed"}},
            "changing":{"kind":"read","inputs":{"x":"t.tick"}}
        }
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
    assert!(live.refresh(&[]).unwrap());
    assert!(live.results().is_empty());
    assert!(live.refresh(&ids[..2]).unwrap());
    assert_eq!(live.results()["changing"]["x"], 7);
}

#[tokio::test]
async fn live_output_failure_clears_only_its_branch_and_recovers_next_frame() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          outputs: () => ({samples: array(number())}),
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
          inputs: () => ({ samples: array(number()) }),
          outputs: () => ({out: array(number())}),
          execute: ({ samples }) => ({out: samples.length === 2 ? ["two"] : samples})
        }"#,
        )
        .await
        .unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    let g = graph(json!({
        "ticks":1000,
        "nodes":{
            "s":{"kind":"source"},
            "b":{"kind":"bad","inputs":{"samples":"s.samples"}},
            "r":{"kind":"repeat","inputs":{"list":"b.out"}},
            "good":{"kind":"repeat","inputs":{"list":"s.samples"}}
        }
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["r".into(), "good".into()];
    assert!(live.refresh(&ids).unwrap());
    assert_eq!(live.results()["r"]["repeated"], json!([0, 0]));
    assert!(live.refresh(&ids).unwrap());
    assert!(live.errors()["b"].starts_with("outputs.out[0]: expected number"));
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
        .register("oscillator", library_node("oscillator"))
        .await
        .unwrap();
    engine
        .register(
            "sink",
            r#"
        export default {
          inputs: () => ({ a: number(), b: number() }),
          outputs: () => ({}), execute({ a, b }) { if (a === null || b !== null) throw Error("sink ran"); return {}; }
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({"nodes":{
        "p":{"kind":"oscillator"},
        "s":{"kind":"sink","inputs":{"a":"p.value"}}
    }}));
    let mut live = engine.live(&g).unwrap();
    assert!(live.refresh(&["s".into()]).unwrap());
    assert!(live.errors().is_empty());
    g.connections.push(wire(["p", "value", "s", "b"]));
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
        outputs: () => ({now:number()}), execute: () => ({now: performance.now()})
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
    let folder = tempfile::tempdir_in("target").unwrap();
    let started = folder.path().real().unwrap().join("started");
    let slow = r#"
        import { writeFileSync } from "node:fs";
        export default {
          settings: { slow: setting(boolean(), true) },
          outputs: () => ({ok: boolean()}),
          execute({ slow }) {
            if (slow) writeFileSync("STARTED", "");
            while (slow) Bun.sleepSync(1);
            return {ok: !slow};
          }
        }"#;
    let slow = slow.replace("STARTED", &started.to_str().unwrap().replace('\\', "/"));
    let mut engine = Engine::new().unwrap();
    engine.register("slow", slow).await.unwrap();
    let mut g = single("slow");
    let mut live = engine.live(&g).unwrap();
    let interrupt = live.interrupt_handle();
    let other = interrupt.clone();
    let cancel = std::thread::spawn(move || {
        until(|| started.exists());
        other.cancel();
    });
    let ids = ["n".into()];
    assert!(interrupt.job(|| live.refresh(&ids)).is_err());
    cancel.join().unwrap();
    g.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&g).unwrap();
    assert!(!live.refresh(&ids).unwrap());
    assert_eq!(live.results()["n"]["ok"], true);
}

#[tokio::test]
async fn a_list_keeps_a_gap_and_a_vector_waits_for_all_of_its_numbers() {
    let mut engine = Engine::new().unwrap();
    engine.register("list", library_node("list")).await.unwrap();
    engine
        .register(
            "n",
            "export default {settings: { v: setting(number(), 1) },outputs:{v:number(),none:number()},execute:({ v })=>({v:v,none:null})}",
        )
        .await
        .unwrap();
    let mut plan = engine.live(&Graph::default()).unwrap();
    let gap = || {
        vec![
            wire(["a", "v", "v", "in0"]),
            wire(["b", "none", "v", "in1"]),
        ]
    };
    for (kind, wires, expected) in [
        ("List", vec![], json!([])),
        (
            "List",
            vec![wire(["a", "v", "v", "in10"]), wire(["b", "v", "v", "in2"])],
            json!([4, -1.5]),
        ),
        ("List", gap(), json!([-1.5, null])),
        (
            "Vector",
            vec![wire(["a", "v", "v", "in0"])],
            json!([-1.5, 0]),
        ),
        ("Vector", gap(), json!(null)),
    ] {
        let length = if kind == "Vector" {
            2
        } else {
            wires.len() as u32
        };
        let nodes = json!({
            "a":{"kind":"n","settings":{"v":-1.5}},
            "b":{"kind":"n","settings":{"v":4}},
            "v":{"kind":"list","settings":{"kind":kind}}
        });
        plan.update(&wired(nodes, wires)).unwrap();
        plan.refresh(&["v".into()]).unwrap();
        assert_eq!(plan.results()["v"]["value"], expected);
        assert_eq!(
            plan.interfaces()["v"].outputs["value"],
            if kind == "Vector" {
                Shape::vector(Some(length), None)
            } else {
                Shape::array(Shape::Number, Some(length))
            }
        );
    }
}

#[tokio::test]
async fn a_list_holds_the_type_of_its_first_cable() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("list", library_node("list")),
        (
            "s",
            r#"import { literal } from "@gemma/core/internal.ts";
            export default {
              outputs: { n: number(), none: number(), text: string(), pick: choice("a", "b"),
                color: color(), pair: vector(2), maybe: union(literal(null), string()),
                mixed: union(number(), string()), unknown: any(), small: struct({ n: number(), x: number() }),
                large: struct({ n: union(number(), literal(null)), x: string(), size: number() }),
                part: struct({ n: number(), x: number() }, "thing"), thing: struct({ n: union(string(), number()) }, "thing") },
              execute: () => ({ n: 2, none: null, text: "hi", pick: "b", color: [1, 0, 0.5, 1],
                pair: [3, 4], maybe: "yes", mixed: 1, unknown: null,
                small: { n: 1, x: 2 }, large: { n: null, x: "a", size: 3 }, part: { n: 1, x: 2 }, thing: { n: "a" } }),
            }"#
            .into(),
        ),
        (
            "open",
            r#"export default {
              inputs: { x: union(number(), string()) },
              outputs: () => ({ y: typeOf("x") ?? union(number(), string()) }),
              execute: ({ x }) => ({ y: x }),
            }"#
            .into(),
        ),
        (
            "strict",
            r#"export default {
              inputs: { x: any() },
              outputs() {
                const x = typeOf("x");
                if (x?.union) throw "One kind only";
                return { y: x ?? any() };
              },
              execute: ({ x }) => ({ y: x }),
            }"#
            .into(),
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = |ports: &[&str]| -> Graph {
        let wires = ports
            .iter()
            .enumerate()
            .map(|(i, port)| wire(["s", port, "l", &format!("in{i}")]));
        wired(json!({"s":{"kind":"s"},"l":{"kind":"list"}}), wires)
    };
    let mut plan = engine.live(&Graph::default()).unwrap();
    let color = json!({"type":"vector","items":{"type":"number"},"length":4,"name":"color"});
    for (ports, items, value) in [
        (
            &["color", "color"][..],
            color.clone(),
            json!([[1, 0, 0.5, 1], [1, 0, 0.5, 1]]),
        ),
        (
            &["color", "pair"],
            json!({"type":"union","union":[color, {"type":"vector","items":{"type":"number"},"length":2}]}),
            json!([[1, 0, 0.5, 1], [3, 4]]),
        ),
        (
            &["text", "pick", "maybe"],
            json!({"type":"string"}),
            json!(["hi", "b", "yes"]),
        ),
        (
            &["unknown", "text"],
            json!({"type":"string"}),
            json!([null, "hi"]),
        ),
        (&["unknown"], json!({"type":"any"}), json!([null])),
        (
            &["small", "large"],
            json!({"type": "struct", "fields": {
                "n": {"type": "union", "union": [{"type": "number"}, {"type": "literal", "literal": null}]},
                "x": {"type": "any"}, "size": {"type": "optional", "optional": {"type": "number"}},
            }}),
            json!([{"n": 1, "x": 2}, {"n": null, "x": "a", "size": 3}]),
        ),
        (
            &["part", "thing"],
            json!({"type": "struct", "fields": {
                "n": {"type": "union", "union": [{"type": "number"}, {"type": "string"}]},
                "x": {"type": "optional", "optional": {"type": "number"}},
            }, "name": "thing"}),
            json!([{"n": 1, "x": 2}, {"n": "a"}]),
        ),
    ] {
        plan.update(&graph(ports)).unwrap();
        plan.refresh(&["l".into()]).unwrap();
        assert_eq!(plan.results()["l"]["value"], value, "{ports:?}");
        assert_eq!(
            serde_json::to_value(&plan.interfaces()["l"].outputs["value"]).unwrap(),
            json!({"type":"array","length":ports.len(),"items":items}),
            "{ports:?}"
        );
    }
    for (ports, message) in [
        (
            &["n", "text"][..],
            "Item 1 is text, but item 0 is a number. Use Record for different types.",
        ),
        (
            &["color", "n"],
            "Item 1 is a number, but item 0 is a color. Use Record for different types.",
        ),
        (&["mixed"], "Item 0 can be a number or text."),
    ] {
        plan.update(&graph(ports)).unwrap();
        let misfits = &plan.interfaces()["l"].misfits;
        assert_eq!(misfits.len(), 1, "{ports:?}");
        let error = misfits.values().next().unwrap().to_string();
        assert!(error.ends_with(message), "{error}");
    }
    for (fed, misfits) in [(&[][..], 0), (&["x"], 1), (&["x", "gone"], 1)] {
        let mut wires = vec![
            wire(["s", "text", "l", "in0"]),
            wire(["o", "y", "l", "in1"]),
        ];
        wires.extend(fed.iter().map(|port| wire(["s", "n", "o", port])));
        let nodes = json!({"s":{"kind":"s"},"o":{"kind":"open"},"l":{"kind":"list"}});
        plan.update(&wired(nodes, wires)).unwrap();
        assert_eq!(plan.interfaces()["l"].misfits.len(), misfits);
        plan.refresh(&["l".into()]).unwrap();
        assert_eq!(plan.results()["l"]["value"][0], "hi");
    }
    for cable in [Some(wire(["o", "y", "k", "x"])), None] {
        let nodes = json!({"o":{"kind":"open"},"k":{"kind":"strict"}});
        plan.update(&wired(nodes, cable)).unwrap();
        assert_eq!(plan.interfaces()["k"].outputs["y"], Shape::Any);
    }
}

#[tokio::test]
async fn settings_are_checked_and_frozen_and_ports_from_code_keep_theirs() {
    let mut engine = Engine::new().unwrap();
    let source = r#"
        const v = [0.5];
        function check({point}) {
          if(!Object.isFrozen(point)) throw Error("mutable setting");
        }
        export default {
          settings: {
            point: setting(any(), v, "", { check(point) { if (!Array.isArray(point) || !point.every(x => Number.isFinite(x) && x >= 0 && x <= 1)) throw "invalid"; } }),
          },
          inputs(config) {check(config); v[0] = 4; return {};},
          outputs(config) {check(config); return {p:vector()};},
          execute(given){check(given);return {p:given.point};}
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
        assert_eq!(engine.check(&g).unwrap()["n"].refused.len(), 1);
        let first = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(first["n"]["p"], json!([0.5]));
    }
    assert_eq!(
        engine.execute("v", &Values::new(), &Values::new()).unwrap()["p"],
        json!([0.5])
    );

    engine
        .register(
            "words",
            r#"export default {
              settings: { text: setting(string(), "gain bias") },
              inputs: ({ text }) => Object.fromEntries(text.split(" ")
                .map(name => [name, name === "name" ? input(string(), "none") : input(number(), 1)])),
              outputs: { told: string() },
              execute: ({ text, ...given }) => ({ told: JSON.stringify(given) }),
            }"#,
        )
        .await
        .unwrap();
    let mut g = single("words");
    let mut plan = engine.live(&g).unwrap();
    for (text, gain, told) in [
        ("gain bias", json!(3), r#"{"gain":3,"bias":1}"#),
        ("name gain", json!(3), r#"{"name":"none","gain":3}"#),
        ("bias", json!(3), r#"{"bias":1}"#),
        ("gain", json!("much"), r#"{"gain":1}"#),
    ] {
        g.nodes[0].config.insert("text".into(), text.into());
        g.nodes[0].config.insert("gain".into(), gain);
        plan.update(&g).unwrap();
        plan.refresh(&["n".into()]).unwrap();
        assert_eq!(plan.results()["n"]["told"], told);
    }

    for (kind, key, fields) in [
        (
            "strict",
            "code",
            "settings: { code: setting(string(), 'fine', '', { check }) }",
        ),
        (
            "codes",
            "code1",
            "inputs: { code: () => input(optional(string()), 'fine', '', { check }) }",
        ),
    ] {
        let source = format!(
            "async function check(code) {{ if (code.includes('bad')) throw {{ message: 'Never say bad', place: [2, 3] }}; }}
            export default {{ {fields} }}"
        );
        plan.register(kind, &source).await.unwrap();
        let (mut g, ids) = (single(kind), ["n".to_owned()]);
        for (code, error) in [("so\n  bad", Some("Never say bad\nbad")), ("so good", None)] {
            g.nodes[0].config.insert(key.into(), code.into());
            plan.update(&g).unwrap();
            until(|| plan.judged().unwrap().is_ready());
            plan.update(&g).unwrap();
            let frame = look(&mut plan, &ids, None);
            assert_eq!(frame.errors.get("n").map(String::as_str), error, "{kind}");
        }
    }
}

#[tokio::test]
async fn open_and_null_ports_run_in_standalone_compiled_and_live_graphs() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "source",
            r#"
        export default {
          outputs: () => ({ samples: array(number()), active: boolean() }),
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
          inputs: () => ({ x: vector(), open: vector(), active: boolean() }),
          outputs: () => ({ n: number(), active: boolean() }),
          execute({ x, open, active }) {
            if (open !== null) throw Error("unwired socket");
            return { n: x === null ? -1 : x.length, active };
          }
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({
        "ticks":1000,
        "nodes":{
            "s":{"kind":"source"},
            "r":{"kind":"repeat","inputs":{"list":"s.samples"}},
            "n":{"kind":"read","inputs":{"x":"r.repeated","active":"s.active"}}
        }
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
            r#"export default {outputs:{value:string()},execute:()=>({value:"Ring"})}"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "number",
            r#"export default {outputs:{value:number()},execute:()=>({value:9})}"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "layout",
            r#"export default {
          settings: ({ plain }) => ({ plain: setting(choice("On", "Off"), "On"), ...plain === "Off" && { note: setting(string(), "Hi") } }),
          inputs({ plain, kind }) {
            const is = (...kinds) => typeOf("kind") || kinds.includes(kind), free = !typeOf("guide");
            return {
              guide:union(any(), array(any())),
              kind:input(string(),"Line"),
              ...is("Ring") && { radius:input(number(),2) },
              ...is("Line", "Ring") && free && { at:input(vector(2),[1,2]) },
              ...is("Grid") && free && { rows:input(number(),3) },
              ...(plain === "Off" || is("Spiral")) && { extra:number() },
            };
          },
          outputs:{value:any()},
          execute:({ radius = 2, at = [1], extra }) => ({value:[radius, at[0], extra ?? null]}),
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
            vec!["radius", "extra"],
            "at extra note radius",
            [2, 1, 0],
        ),
        (
            json!({"kind":"Ring"}),
            vec!["guide"],
            "at extra note rows",
            [2, 1, 0],
        ),
        (
            json!({"kind":"Spiral"}),
            vec!["extra"],
            "at note radius rows",
            [2, 1, 9],
        ),
        (json!({}), vec!["kind"], "note", [2, 1, 0]),
    ];
    let mut live = engine.live(&graph(json!({"nodes":{}}))).unwrap();
    for (config, cabled, unused, value) in cases {
        let wires = cabled.iter().map(|port| {
            let from = if *port == "kind" { "t" } else { "x" };
            wire([from, "value", "n", port])
        });
        let nodes = json!({
            "t":{"kind":"text"},
            "x":{"kind":"number"},
            "n":{"kind":"layout","settings":config}
        });
        live.update(&wired(nodes, wires)).unwrap();
        live.refresh(&["n".into()]).unwrap();
        let spec = &live.interfaces()["n"];
        let names: Vec<_> = spec.unused.iter().map(String::as_str).collect();
        assert_eq!(names.join(" "), unused, "{config} {cabled:?}");
        assert_eq!(spec.inputs.len(), 6);
        let shown = &look(&mut live, &["n".into()], None).displays["n"];
        assert!(shown["card"]["root"].is_object(), "{shown}");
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
          outputs: () => ({first:number(), vector:vector(2)}),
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
          settings: { gain: setting(number(), 2) }, inputs: () => ({ pos:vector() }),
          outputs: () => ({scaled:vector(2)}),
          display(given) {
            const shape = typeOf("pos");
            if (!Object.isFrozen(given) || !Object.isFrozen(shape)) throw Error("mutable");
            return gp.text([!!shape, shape?.length, given.pos?.[0] ?? "empty"].join("/"))
                .child(gp.text(given.gain).edit("gain"));
          },
          execute({ pos, gain }) {return {scaled:pos?.map(v=>v*gain) ?? null}}
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(json!({
        "ticks":1000,
        "nodes":{"s":{"kind":"source"},"v":{"kind":"view","inputs":{"pos":"s.vector"}}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["v".into()];
    let before = look(&mut live, &ids, None).displays;
    assert_eq!(before["v"]["card"]["root"]["text"], "true/2/empty");
    assert_eq!(
        before["v"]["card"]["root"]["children"][0]["edit"]["binding"],
        "gain"
    );
    for label in ["true/2/0", "true/2/empty", "true/2/2"] {
        live.step().unwrap();
        let frame = look(&mut live, &ids, None);
        assert!(frame.errors.is_empty());
        let d = &frame.displays["v"];
        assert_eq!(d["card"]["root"]["text"], label);
    }
    g.connections.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    let frame = look(&mut live, &ids, None);
    assert_eq!(frame.displays["v"]["card"]["root"]["text"], "false//empty");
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
          display: (_, {echo}) => gp.text(echo),
          execute: ({ value }) => ({ echo: value })
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({"nodes":{
        "t":{"kind":"ticker"},
        "r":{"kind":"reader","inputs":{"value":"t.calls"}}
    }}));
    let mut live = engine.live(&g).unwrap();
    let output = &g.connections[0].from;
    for i in 1..=3 {
        live.step().unwrap();
        let frame = look(&mut live, &["r".into()], Some(output));
        assert_eq!(frame.sample, Some(i.to_string()));
        assert!(frame.flowing.contains(output));
        assert_eq!(frame.displays["r"]["card"]["root"]["text"], i.to_string());
        assert!(!frame.displays.contains_key("t"));
    }
    let frame = look(&mut live, &[], Some(output));
    assert_eq!(frame.sample.as_deref(), Some("3"));
    assert!(frame.displays.is_empty());
    assert!(look(&mut live, &[], None).sample.is_none());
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
    g.ticks = 1000;
    let mut live = engine.live(&g).unwrap();
    for on in [true, false, true] {
        live.step().unwrap();
        let frame = look(&mut live, &["n".into()], None);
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
async fn wire_samples_count_what_is_large() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "values",
            r#"
        export default {
          outputs: () => ({ empty: number(), text: string(), list: vector(), sound: sound() }),
          execute: () => ({
            empty: null, text: "one\ntwo", list: Array.from({length:1000}, (_,i) => i),
            sound: {rate:48000, samples:new Float32Array(800)}
          })
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("values")).unwrap();
    live.refresh(&["n".into()]).unwrap();
    for (port, expected) in [
        ("empty", "Nothing"),
        ("text", "“one\ntwo”"),
        ("list", "1,000 items"),
        ("sound", "Sound"),
    ] {
        let output = gemma::Endpoint {
            node: "n".into(),
            port: port.into(),
        };
        let frame = look(&mut live, &[], Some(&output));
        assert!(frame.errors.is_empty(), "{:?}", frame.errors);
        assert_eq!(frame.sample.as_deref(), Some(expected));
    }
}

#[tokio::test]
async fn display_errors_are_local_and_the_other_cards_keep_updating() {
    let limit = std::time::Duration::from_secs(2);
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), limit).unwrap();
    engine
        .register(
            "meter",
            r#"
        let calls = 0;
        export default {
          outputs: () => ({unused:number(),level:number()}),
          display() { return gp.text(++calls); },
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
          outputs: () => ({}),
          display(){return gp.text("x").edit("missing")}, execute(){return {}}
        }"#,
        )
        .await
        .unwrap();
    let g = graph(json!({"ticks":1000,"nodes":{"b":{"kind":"bad"},"p":{"kind":"meter"}}}));
    let mut live = engine.live(&g).unwrap();
    let ids = ["p".into(), "b".into()];
    look(&mut live, &ids, None);
    for _ in 0..3 {
        live.step().unwrap();
        let frame = look(&mut live, &ids, None);
        assert!(frame.errors.is_empty());
        assert!(
            frame.displays["b"]["error"]
                .as_str()
                .unwrap()
                .contains("missing")
        );
        assert_eq!(frame.displays["p"]["card"]["root"]["text"], "1");
    }
}

#[tokio::test]
async fn node_names_are_display_metadata_and_fall_back_to_the_registration_key() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default {
        outputs: () => ({}), execute:()=>({})
    }"#;
    engine.register("plain", source).await.unwrap();
    assert_eq!(engine.name("plain"), Some("plain"));
    for bad in ["42", "null", "'   '"] {
        assert!(
            engine
                .register(
                    "named",
                    source.replace("outputs:", &format!("name:{bad}, outputs:"))
                )
                .await
                .is_err()
        );
    }
    engine
        .register(
            "named",
            source.replace("outputs:", "name:'Linear Blend', outputs:"),
        )
        .await
        .unwrap();
    assert_eq!(engine.name("named"), Some("Linear Blend"));
    assert!(engine.config("named").unwrap().is_empty());
    let live = engine.live(&single("named")).unwrap();
    assert_eq!(live.name("named"), Some("Linear Blend"));
}

#[tokio::test]
async fn a_node_tells_which_words_name_its_choices() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default {
        settings: {
          mood: setting(choice("Calm", "Loud"), "Calm"),
          way: setting(choice("Loud", "Left"), "Loud"),
          size: setting(number(), 1),
        },
        inputs: { voice: input(choice("Loud", "Low"), "Low") },
    }"#;
    engine.register("moods", source).await.unwrap();
    let choices = json!({
        "Loud": {"voice": "Loud", "mood": "Loud", "way": "Loud"}, "Low": {"voice": "Low"},
        "Calm": {"mood": "Calm"}, "Left": {"way": "Left"}
    });
    assert_eq!(json!(engine.metadata("moods").unwrap().choices), choices);
}

#[tokio::test]
async fn a_box_can_align_both_ports() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "aligned",
            r#"
        export default {
          inputs: () => ({ x: vector() }), outputs: () => ({ x: vector() }),
          display: (_, {x}) => {
            const ends = { input: "x", output: "x", at: 0.25, add: true };
            return gp.text(x).ports(ends);
          },
          execute: () => ({ x: [1, 2] })
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("aligned")).unwrap();
    live.refresh(&["n".into()]).unwrap();
    let frame = look(&mut live, &["n".into()], None);
    let display = &frame.displays["n"];
    let root = &display["card"]["root"];
    assert_eq!(
        root["anchors"],
        json!([{"input":"x","output":"x","at":0.25}])
    );
}

#[tokio::test]
async fn invalid_anchors_only_affect_the_display() {
    for (kind, parts, error) in [
        (
            "position",
            r#"gp.text("X").ports({ input: "x", at: 1.5 })"#,
            "expected a position from 0 to 1",
        ),
        (
            "missing",
            r#"gp.text("X").ports({})"#,
            "expected an input or output",
        ),
        (
            "unknown",
            r#"gp.text("X").ports({ output: "y" })"#,
            "unknown output y",
        ),
        (
            "duplicate",
            r#"gp.text("X").ports({ input: "x" }), gp.text("Y").ports({ input: "x" })"#,
            "duplicate input anchor x",
        ),
    ] {
        let code = format!(
            r#"
            export default {{
              inputs: () => ({{ x: number() }}), outputs: () => ({{ x: number() }}),
              display: () => gp.row().children([{parts}]), execute: () => ({{ x: 0 }})
            }}"#
        );
        let mut engine = Engine::new().unwrap();
        engine.register(kind, &code).await.unwrap();
        let mut live = engine.live(&single(kind)).unwrap();
        let frame = look(&mut live, &["n".into()], None);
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
            "own",
            r#"export default new class {
        metadata = { by: "someone" };
        [Symbol("mine")] = 1;
        get output() { return 2; }
        inputs = { a: { ...input(number(), 3), note: "mine" } };
        outputs = { b: output(number()) };
        execute({ a }) { return { b: a * 2 }; }
    }"#,
        )
        .await
        .unwrap();
    assert_eq!(engine.execute("own", &empty, &empty).unwrap()["b"], 6);
    engine
        .register(
            "stub",
            r#"export default {
        settings: { message: setting(string(), "hello"), number: setting(number(), 1), enabled: setting(boolean(), true) },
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
        "export default null",
    ] {
        assert!(engine.register("bad", source).await.is_err(), "{source}");
    }
    let mut live = engine.live(&single("stub")).unwrap();
    let display = look(&mut live, &["n".into()], None).displays;
    assert!(display["n"]["card"]["root"].is_object());
}

#[tokio::test]
async fn a_text_can_have_any_line_break() {
    let text = "one\u{2028}two\u{2029}three\u{85}four\r\nfive\u{b}";
    let mut engine = Engine::new().unwrap();
    engine.register("text", library_node("text")).await.unwrap();
    let mut plan = engine
        .compile(&graph(
            json!({"nodes":{"n":{"kind":"text","settings":{"text":text}}}}),
        ))
        .unwrap();
    for _ in 0..3 {
        assert_eq!(plan.run().unwrap()["n"]["text"], text);
    }
}

#[tokio::test]
async fn trig_is_exact_at_quarter_turns_and_tells_that_a_pole_has_no_value() {
    let mut engine = Engine::new().unwrap();
    engine.register("trig", library_node("trig")).await.unwrap();
    let root = 3_f64.sqrt();
    for (name, at_thirty, quadrants) in [
        ("Sin", 0.5, [Some(0.), Some(1.), Some(0.), Some(-1.)]),
        ("Cos", root / 2., [Some(1.), Some(0.), Some(-1.), Some(0.)]),
        ("Tan", 1. / root, [Some(0.), None, Some(0.), None]),
    ] {
        let config = Values::from([("op".into(), json!(name))]);
        let mut sample = |value: f64| {
            let inputs = Values::from([("angle".into(), json!(value))]);
            let outputs = engine.execute("trig", &config, &inputs);
            let result = outputs.map(|outputs| outputs["result"].as_f64().unwrap());
            result.map_err(|error| error.to_string())
        };
        assert!((sample(30.).unwrap() - at_thirty).abs() < 1e-12, "{name}");
        for n in -4_i32..=5 {
            let pole = format!("{name} has no value at {}°", 90 * n);
            let expected = quadrants[n.rem_euclid(4) as usize].ok_or(pole);
            assert_eq!(sample(90. * n as f64), expected, "{name} at {n}");
        }
    }
}

#[tokio::test]
async fn math_takes_one_or_two_operands_and_tells_why_there_is_no_result() {
    let mut engine = Engine::new().unwrap();
    engine.register("math", library_node("math")).await.unwrap();
    let mut run = |op: Option<&str>, a: Value, b: Value| {
        let config = Values::from_iter(op.map(|op| ("op".into(), json!(op))));
        let mut inputs = Values::from([("a".into(), a), ("b".into(), b)]);
        inputs.retain(|_, value| !value.is_null());
        let outputs = engine.execute("math", &config, &inputs);
        let value = outputs.map_err(|error| error.to_string())?["result"].as_f64();
        assert!(value != Some(0.) || value.unwrap().is_sign_positive());
        Ok(value)
    };
    let outcome = |expected: Result<f64, &str>| expected.map(Some).map_err(String::from);
    let (huge, zero) = ("The result is too large", "B must not be 0");
    assert_eq!(run(None, json!(2), json!(3)), Ok(Some(5.)));
    for (op, a, b, expected) in [
        ("Add", 1e308, 1e308, Err(huge)),
        ("Subtract", 2., 5., Ok(-3.)),
        ("Subtract", 5., 2., Ok(3.)),
        ("Multiply", -0.5, 4., Ok(-2.)),
        ("Multiply", -1., 0., Ok(0.)),
        ("Divide", 1., 4., Ok(0.25)),
        ("Divide", 4., 1., Ok(4.)),
        ("Divide", 0., 5., Ok(0.)),
        ("Divide", 5., 0., Err(zero)),
        ("Divide", 0., 0., Err(zero)),
        ("Divide", 1e200, 1e-200, Err(huge)),
        ("Power", 2., 10., Ok(1024.)),
        ("Power", 10., 2., Ok(100.)),
        ("Power", 0., 0., Ok(1.)),
        ("Power", 0., -1., Err("A must not be 0")),
        ("Power", 4., 0.5, Ok(2.)),
        ("Power", -2., 3., Ok(-8.)),
        ("Power", -8., 1. / 3., Err("B must be whole")),
        ("Power", 10., 400., Err(huge)),
        ("Power", 10., -400., Ok(0.)),
        ("Min", -2., 3., Ok(-2.)),
        ("Max", -2., 3., Ok(3.)),
        ("Mod", 0., 8., Ok(0.)),
        ("Mod", 8., 8., Ok(0.)),
        ("Mod", 9., 8., Ok(1.)),
        ("Mod", -1., 3., Ok(2.)),
        ("Mod", 50., 1., Ok(0.)),
        ("Mod", -0.25, 3., Ok(2.75)),
        ("Mod", 9007199254740991., 9007199254740990., Ok(1.)),
        ("Mod", 1e200, 2e200, Ok(1e200)),
        ("Mod", 1e-200, 2., Ok(1e-200)),
        ("Mod", -1e-200, 2., Ok(0.)),
        ("Mod", 5.5, 2.5, Ok(0.5)),
        ("Mod", 1., -3., Ok(-2.)),
        ("Mod", -1., -3., Ok(-1.)),
        ("Mod", 6., -3., Ok(0.)),
        ("Mod", 1., 0., Err(zero)),
    ] {
        let found = run(Some(op), json!(a), json!(b));
        assert_eq!(found, outcome(expected), "{a} {op} {b}");
        assert_eq!(run(Some(op), Value::Null, json!(b)), Ok(None), "{op} {b}");
    }
    for (op, a, expected) in [
        ("Negate", 3., Ok(-3.)),
        ("Negate", 0., Ok(0.)),
        ("Abs", -3.5, Ok(3.5)),
        ("Floor", -2.5, Ok(-3.)),
        ("Ceil", 2.1, Ok(3.)),
        ("Ceil", -0.5, Ok(0.)),
        ("Round", 2.5, Ok(3.)),
        ("Round", -2.5, Ok(-2.)),
        ("Round", -0.4, Ok(0.)),
        ("Round", 0.49999999999999994, Ok(0.)),
        ("Root", 2.25, Ok(1.5)),
        ("Root", 0., Ok(0.)),
        ("Root", -1., Err("A must be 0 or more")),
        ("Exp", 0., Ok(1.)),
        ("Exp", 1000., Err(huge)),
        ("Ln", 1., Ok(0.)),
        ("Ln", 0., Err("A must be above 0")),
        ("Ln", -1., Err("A must be above 0")),
    ] {
        for b in [Value::Null, json!(0), json!(7)] {
            assert_eq!(run(Some(op), json!(a), b), outcome(expected), "{op} {a}");
        }
        assert_eq!(run(Some(op), Value::Null, json!(7)), Ok(None), "{op} null");
    }
    for op in [json!("cosh"), json!("toString"), Value::Null] {
        assert_ne!(refused(&mut engine, "math", &json!({"op": op})), "");
    }
    for op in ["Add", "Root"] {
        let config = Values::from([("op".into(), json!(op))]);
        let spec = engine.resolve("math", &config).unwrap();
        assert_eq!(spec.inputs.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(spec.unused.contains("b"), op == "Root");
        assert_eq!(spec.config["op"], op);
    }
}

#[tokio::test]
async fn live_exceptions_publish_null_on_every_port_and_keep_the_original_stack() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "bad",
            r#"
        interface Both { a: number; b: string }
        function broken(): Both { throw new RangeError("outside bounds"); }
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
            execute: ({ a, b }) => ({ result: a === null && b === null })
        }
    "#,
        )
        .await
        .unwrap();
    let g = graph(json!({"nodes":{
        "bad":{"kind":"bad"},
        "reader":{"kind":"reader","inputs":{"a":"bad.a","b":"bad.b"}}
    }}));
    let ids = ["bad".into(), "reader".into()];
    let mut live = engine.live(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["reader"]["result"], true);
    assert_eq!(
        serde_json::to_value(&live.results()["bad"]).unwrap(),
        json!({"a":null,"b":null})
    );
    let frame = look(&mut live, &ids, Some(&g.connections[0].from));
    assert_eq!(frame.sample.as_deref(), Some("Nothing"));
    assert!(!frame.flowing.contains(&g.connections[0].from));
    assert_eq!(frame.errors.len(), 1);
    let trace = &frame.errors["bad"];
    let place = "outside bounds\n    at broken (/node-1.ts:3:";
    assert!(trace.starts_with(place), "{trace}");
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
        include_str!("../src/prelude.ts"),
        std::time::Duration::from_millis(100),
    )
    .unwrap();
    engine
        .register(
            "slow",
            r#"
        export default {
            settings: { slow: setting(boolean(), true) },
            outputs: () => ({ a: number() }),
            execute({ slow }) { while(slow) {} return {a:3}; },
            display({ slow }) { while(slow) Bun.sleepSync(1); return gp.div(); }
        }"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        json!({"nodes":{"bad":{"kind":"slow"},"ok":{"kind":"slow","settings":{"slow":false}}}}),
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["bad".into(), "ok".into()];
    live.refresh(&ids).unwrap();
    until(|| {
        let frame = look(&mut live, &ids, None);
        assert!(frame.errors["bad"].contains("took longer"));
        let error = frame.displays.get("bad").map(|face| &face["error"]);
        error.is_some_and(|error| error.to_string().contains("took longer"))
    });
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
            settings: { gain: setting(number(), 2) },
            inputs: ports,
            outputs: { point: struct({ point: number(), calls: number() }) },
            execute(given) {
                ports.other = number();
                if (Object.hasOwn(given, "other")) throw Error("mutated port declaration");
                const point = given.x === null ? -1 : given.x * given.gain;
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
    let err = engine
        .register("bad", "export default { outputs: { x: number } }")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("number()?"), "{err}");
    for (kind, body, message) in [
        (
            "raw",
            "outputs: { x: number() }, execute: () => 1",
            "such as { x: … }",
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
        settings: {
          n: setting(number({ min: 1, max: 3, step: 1 }), 2),
          mode: setting(choice("a", "b"), "a"),
          pos: setting(vector(2), [1,2]),
          enabled: setting(boolean(), true),
          gain: setting(number(), 1),
          name: setting(string(), "Hello"),
        },
        inputs: ({ n }) => ({ value: vector(n), cost: i => input(i < 2 ? number() : optional(number()), 5) })
    }"#;
    assert!(
        engine
            .register("bad", source.replace("vector(2), [1,2]", "vector(2), [1]"))
            .await
            .is_err()
    );
    engine.register("checked", source).await.unwrap();
    for (key, bad) in [
        ("n", json!("2")),
        ("mode", json!("c")),
        ("pos", json!([2])),
        ("pos", json!([1, false])),
        ("enabled", json!(0)),
        ("gain", json!("1")),
        ("name", json!(null)),
    ] {
        assert_ne!(
            refused(&mut engine, "checked", &json!({key: bad})),
            "",
            "{key}"
        );
    }
    let config = Values::from([
        ("n".into(), json!(3)),
        ("mode".into(), json!("b")),
        ("cost1".into(), json!(9)),
    ]);
    let ports = engine.resolve("checked", &config).unwrap();
    assert_eq!(ports.config["cost0"], 5);
    assert_eq!(ports.config["cost1"], 9);
}

#[tokio::test]
async fn a_check_reaches_every_input_of_a_group_and_of_a_function() {
    for (kind, own, first, inputs) in [
        (
            "group",
            "cost1",
            6,
            "{ cost: i => input(i < 2 ? number() : optional(number()), 5 + i, '', { check }) }",
        ),
        (
            "open",
            "size",
            5,
            "() => ({ size: input(number(), 5, '', { check }) })",
        ),
    ] {
        let mut engine = Engine::new().unwrap();
        let source = format!(
            "function check(n) {{ if (n < 1) throw 'No less than one'; }}
            export default {{ inputs: {inputs} }}"
        );
        engine.register(kind, source).await.unwrap();
        let given = |n: u32| Values::from([(own.into(), json!(n))]);
        let fresh = engine.resolve(kind, &Values::new()).unwrap();
        assert_eq!(fresh.config[own], first);
        assert_eq!(engine.resolve(kind, &given(2)).unwrap().config[own], 2);
        let error = refused(&mut engine, kind, &json!({own: 0}));
        assert!(error.contains("No less than one"), "{error}");
        let mut live = engine.live(&Graph::default()).unwrap();
        assert_eq!(live.misfits(kind, &given(0)).unwrap(), [own]);
    }
}

async fn counted() -> (Engine, Graph) {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.ts"),
        std::time::Duration::from_secs(2),
    )
    .unwrap();
    for (kind, source) in [
        (
            "source",
            r#"let asked = 0; export default {
                settings: { n: setting(number(), 2), die: setting(boolean(), false) },
                outputs({ n }) { asked++; return {v:vector(n), asked:number(), runs:number()} },
                execute({ die, n }, last) { performance.now();
                    if (die) process.exit(3);
                    return {v:Array(n).fill(n), asked, runs:(last.runs ?? 0) + 1};
                },
                display: (_, {runs}) => gp.text(runs),
            }"#,
        ),
        (
            "pass",
            r#"let asked = 0; export default {
                inputs: { v:vector() },
                outputs() { asked++; return {v:typeOf("v"), asked:number()} },
                execute: ({ v }) => (performance.now(), ({v:v, asked})),
                display: ({v}) => gp.text(JSON.stringify([typeOf("v"), v])),
            }"#,
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = graph(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"pass","inputs":{"v":"a.v"}},
        "other":{"kind":"source"}
    }}));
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
    let mut last = live.interfaces().clone();
    let mut new = |live: &gemma::LiveGraph| {
        let old = std::mem::replace(&mut last, live.interfaces().clone());
        let new = live.interfaces().iter();
        let new = new.filter(|(id, spec)| !Arc::ptr_eq(&old[*id], spec));
        new.map(|(id, _)| id.clone()).collect::<Vec<_>>()
    };
    g.nodes[2].config.insert("n".into(), json!(5));
    live.update(&g).unwrap();
    assert_eq!(new(&live), ["other"]);
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 1, first[1]]);
    assert_eq!(live.results()["other"]["v"], json!([5, 5, 5, 5, 5]));
    assert_eq!(live.results()["other"]["runs"], 1);
    assert_eq!(live.results()["a"]["runs"], 2);

    g.nodes[0].config.insert("n".into(), json!(3));
    live.update(&g).unwrap();
    assert_eq!(new(&live), ["a", "b"]);
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 2, first[1] + 1]);
    assert_eq!(live.results()["b"]["v"], json!([3, 3, 3]));
    assert_eq!(
        live.interfaces()["b"].outputs["v"],
        Shape::vector(Some(3), None)
    );

    g.nodes[0].config.insert("n".into(), json!(2));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(asked(&live), [first[0] + 2, first[1] + 1]);

    new(&live);
    g.nodes[0].config.insert("die".into(), json!(true));
    live.update(&g).unwrap();
    assert_eq!(new(&live), ["a"]);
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
        let drawn = look(live, &ids, None).displays;
        let preview = live.prepare_preview(&ids, None, false)(&mut steady).unwrap();
        assert!(preview.errors.is_empty());
        assert_eq!(preview.displays, drawn);
        if late {
            let preview = live.prepare_preview(&ids, None, false)(&mut rare).unwrap();
            assert_eq!(preview.displays, drawn);
        }
        drawn["b"]["card"]["root"]["text"]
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
    g.nodes.push(Node::new("other", "pass"));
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
    g.ticks = 60;
    live.update(&g).unwrap();
    check(&mut live, true);
}

const DOUBLE: &str = "export default {
    inputs: { n: number() }, outputs: { n: number() },
    execute: ({ n }) => ({ n: n === null ? null : n * 2 }),
}";

#[tokio::test]
async fn a_value_of_unknown_type_is_checked_where_it_arrives() {
    let mut engine = Engine::new().unwrap();
    engine.register("double", DOUBLE).await.unwrap();
    let mut live = engine.live(&Graph::default()).unwrap();
    let wrong = "N needs a number, but text arrived.";
    let listed = "N needs a number, but a list of 2 numbers arrived. A Pick in between gives it one at a time.";
    let (one, many) = ("any()", "array(any())");
    for (i, (shape, value, expected, error)) in [
        (one, json!(3), json!(6), None),
        (one, json!("x"), json!(null), Some(wrong)),
        (one, json!([1, 2]), json!(null), Some(listed)),
        (one, json!(null), json!(null), None),
        (many, json!([1, "x", 3]), json!([2, null, 6]), Some(wrong)),
        (many, json!([1, 2]), json!([2, 4]), None),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = format!("source{i}");
        let source = format!(
            "export default {{ outputs: {{ x: {shape} }}, execute: () => ({{ x: {value} }}) }}"
        );
        live.register_at(&kind, &source, None).unwrap();
        live.update(&graph(json!({"nodes":{
            "s":{"kind":kind},
            "d":{"kind":"double","inputs":{"n":"s.x"}}
        }})))
        .unwrap();
        live.refresh(&["d".into()]).unwrap();
        assert_eq!(live.results()["d"]["n"], expected, "{value}");
        let found = live.errors().get("d");
        assert_eq!(found.is_some(), error.is_some(), "{value}: {found:?}");
        assert!(error.is_none_or(|text| found.unwrap().contains(text)));
    }
}

#[tokio::test]
async fn a_face_sees_no_type_after_the_cable_comes_out() {
    let mut engine = Engine::new().unwrap();
    engine.register("double", DOUBLE).await.unwrap();
    let source = r#"export default {
        inputs: { x: optional(any()) },
        display: () => gp.text(typeOf("x")?.type ?? "empty"),
    }"#;
    engine.register("face", source).await.unwrap();
    let mut g = graph(json!({"nodes":{
        "s":{"kind":"double"}, "f":{"kind":"face","inputs":{"x":"s.n"}}
    }}));
    let mut live = engine.live(&g).unwrap();
    let mut shown = |g: &Graph| {
        live.update(g).unwrap();
        look(&mut live, &["f".into()], None).displays["f"]["card"]["root"]["text"].clone()
    };
    assert_eq!(shown(&g), "number");
    g.connections.clear();
    assert_eq!(shown(&g), "empty");
}

#[tokio::test]
async fn a_node_with_memory_keeps_the_type_of_its_last_cable() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default { outputs: { x: array(number()) }, execute: () => ({ x: [1, 2] }) }",
        ),
        (
            "keep",
            r#"export default {
                inputs: { x: union(any(), array(any())) }, outputs: () => ({ x: typeOf("x") }),
                execute: ({ x }, last) => (performance.now(), ({ x: x ?? last.x ?? null })),
            }"#,
        ),
        ("double", DOUBLE),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let at = |wires: Vec<Connection>| {
        let nodes = json!({"s":{"kind":"source"},"k":{"kind":"keep"},"d":{"kind":"double"}});
        wired(nodes, wires)
    };
    let (before, after) = (wire(["s", "x", "k", "x"]), wire(["k", "x", "d", "n"]));
    let mut live = engine.live(&at(vec![after.clone()])).unwrap();
    for (wires, expected) in [
        (vec![after.clone()], json!(null)),
        (vec![before, after.clone()], json!([2, 4])),
        (vec![after.clone()], json!([2, 4])),
        (vec![], json!(null)),
        (vec![after], json!([2, 4])),
    ] {
        live.update(&at(wires)).unwrap();
        live.refresh(&["d".into()]).unwrap();
        assert_eq!(live.results()["d"]["n"], expected);
        assert!(live.errors().is_empty(), "{:?}", live.errors());
    }
}

#[test]
fn a_type_read_from_a_cable_can_be_declared_again() {
    let mut engine = Engine::new().unwrap();
    let node = r#"const form = struct({
        to: address("midi:", { save: true }),
        point: vector(2, { names: ["East", "North"], min: 1, max: 4, unit: "m" }),
        one: choice("x"), either: choice("x", null), both: union(choice("x"), choice("y")),
        geometry: mesh({ color: color() })
    });
    export default {
        inputs: { prior: any() },
        outputs: () => ({ next: form, copy: typeOf("prior"), words: string() }),
        execute() {
            const fields = typeOf("prior").fields;
            return { words: JSON.stringify([fields.to, fields.point, fields.one.type,
                fields.either.type, fields.both.type, fields.geometry.mesh.color.type]) };
        }
    }"#;
    engine.register_at("copy", node, None).unwrap();
    let g = graph(json!({"nodes":{"a":{"kind":"copy","inputs":{"prior":"~a.next"}}}}));
    let mut plan = engine.compile(&g).unwrap();
    let outputs = &plan.interfaces()["a"].outputs;
    assert_eq!(outputs["copy"], outputs["next"]);
    let frame = plan.run_at(Duration::ZERO).unwrap();
    let fields: Value = serde_json::from_str(frame["a"]["words"].as_str().unwrap()).unwrap();
    assert_eq!(
        fields[0],
        json!({"type":"address","address":"midi:","save":true})
    );
    assert_eq!(fields[1]["names"], json!(["East", "North"]));
    assert_eq!(fields[1]["min"], 1);
    assert_eq!(fields[1]["max"], 4);
    assert_eq!(fields[1]["unit"], "m");
    assert_eq!(
        fields.as_array().unwrap()[2..],
        ["choice", "choice", "union", "color"]
    );
}

#[test]
fn node_methods_receive_the_exported_object() {
    let mut engine = Engine::new().unwrap();
    let source = r#"import { node } from "@gemma/core";
    const sample = node({
        table: [3, 5, 8],
        at(index) {
            if (this !== sample) throw Error("wrong object");
            return this.table[index];
        },
        name() { return "Value " + this.at(0); },
        settings() { return { index: setting(number(), this.at(0) - 2) }; },
        inputs({ index }) { return { n: input(number(), this.at(index)) }; },
        outputs() { return { result: this.at(0) && number() }; },
        execute({ n }) { return { result: n + this.at(2) }; },
        display(_, { result }) { return gp.text("Total " + (result + this.at(0))); }
    });
    export default sample"#;
    engine.register_at("sample", source, None).unwrap();
    let ports = engine.resolve("sample", &Values::new()).unwrap();
    assert_eq!(ports.labels.title.as_deref(), Some("Value 3"));
    let mut live = engine
        .live(&graph(json!({"nodes":{"n":{"kind":"sample"}}})))
        .unwrap();
    live.step().unwrap();
    let frame = look(&mut live, &["n".into()], None);
    assert_eq!(frame.displays["n"]["card"]["root"]["text"], "Total 16");
}

#[test]
fn declarations_can_read_their_arguments_through_all() {
    let mut engine = Engine::new().unwrap();
    let node = r#"export default {
        settings: { size: setting(number(), 3) },
        name: () => "Size " + all()[0].size,
        inputs: () => ({ amount: input(number(), all()[0].size) }),
        outputs: () => ({ list: array(number(), all()[0].amount + all()[1].item) })
    }"#;
    engine.register_at("sample", node, None).unwrap();
    let options = serde_json::from_value(json!({"size": 7})).unwrap();
    let ports = engine.resolve("sample", &options).unwrap();
    assert_eq!(ports.labels.title.as_deref(), Some("Size 7"));
    assert_eq!(ports.outputs["list"], Shape::array(Shape::Number, Some(7)));
}

#[test]
fn port_getters_are_read_only_for_their_side() {
    let mut engine = Engine::new().unwrap();
    let node = r#"class Port {
        get input() { return number(); }
        get value() { return 12; }
        get words() { return "A dozen."; }
        get other() { throw "unused"; }
    }
    class Result {
        get output() { return number(); }
        get label() { return "Count"; }
        get check() { throw "no check"; }
        get value() { throw "no default"; }
    }
    let called = false;
    export default {
        get name() {
            if (called) throw "repeated name";
            called = true;
            return "Port";
        },
        settings: { size: Object.create({ setting: number(), value: 7 }) },
        inputs: { dozen: new Port(), bare: { ...number(), get note() { throw "unused"; } } },
        outputs: { amount: new Result() },
    }"#;
    engine.register_at("port", node, None).unwrap();
    let ports = engine.resolve("port", &Values::new()).unwrap();
    assert_eq!(ports.config["size"], 7);
    assert_eq!(ports.locals["dozen"], 12);
    assert_eq!(ports.words(true, "dozen"), Some("A dozen."));
    assert_eq!(ports.labels.outputs["amount"], "Count");

    let mut live = engine.live(&graph(json!({"nodes":{}}))).unwrap();
    let invalid = r#"let called = false;
    export default {
        icon: "invalid",
        settings: { size: setting(number(), 7) },
        outputs() {
            const n = all()[0].size;
            return { list: { get output() {
                if (called) throw "repeated output";
                called = true;
                return array(number(), n);
            } } };
        }
    }"#;
    assert!(live.register_at("broken", invalid, None).is_err());
    let recovered = live.recover_ports().unwrap();
    assert_eq!(recovered["outputs"]["list"]["output"]["length"], 7);
}

#[test]
fn a_port_says_what_it_does_whatever_kind_of_port_it_is() {
    let mut engine = Engine::new().unwrap();
    let node = r#"export default {
        inputs: () => ({
          radius: input(number(), 20, "How far it spreads."),
          image: input(union(any(), array(any())), null, "The picture to soften."),
          map: input(optional(union(any(), array(any()))), null, "Where it spreads."),
          item: () => input(optional(union(any(), array(any()))), null, "One more."),
          quiet: union(any(), array(any())),
        }),
        outputs: { image: output(any(), "The soft picture.") },
    }"#;
    engine.register_at("blur", node, None).unwrap();
    let words = engine.resolve("blur", &Values::new()).unwrap();
    assert_eq!(words.words(true, "radius"), Some("How far it spreads."));
    assert_eq!(words.words(true, "image"), Some("The picture to soften."));
    assert_eq!(words.words(true, "map"), Some("Where it spreads."));
    assert_eq!(words.words(true, "item12"), Some("One more."));
    assert_eq!(words.words(true, "quiet"), None);
    assert_eq!(words.words(false, "image"), Some("The soft picture."));
    assert_eq!(words.role("map"), gemma::Role::Optional);
    assert_eq!(words.locals["radius"], 20);
    let node = "export default { inputs: { image: input(union(any(), array(any())), null, 3) } }";
    assert!(
        engine.register_at("wrong", node, None).is_err()
            || engine.resolve("wrong", &Values::new()).is_err()
    );
}
