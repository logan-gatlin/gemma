use crate::common::{library_node, refused, wire, wired};
use crate::fixture::Fixture;
use crate::{patience::until, shown::look};
use gemma::{Connection, Engine, Error, Graph, GraphError, LiveGraph, Node, Shape, Values};
use gemma_shared::Real as _;
use serde_json::{Value, json};
use std::time::Duration;

fn graph(data: Value) -> Graph {
    serde_json::from_value(data).unwrap()
}

fn single(kind: &str) -> Graph {
    graph(json!({"nodes":{"n":{"kind":kind}}}))
}

const BLEND: &str = "export default class {
    static test = 'in color*:color weights:number[]; out mixed:color';
    execute([{ color: all }]) {
        return [{ mixed: [0, 1, 2, 3].map(i => all.reduce((sum, color) => sum + color[i], 0) / all.length) }];
    }
}";

fn mixer() -> (Engine, Graph) {
    let graph = graph(json!({"nodes":{
        "blend":{"kind":"blend","inputs":{"color0":"warm.color","color1":"cool.color"}},
        "warm":{"kind":"tint","values":{"color":[1,0,0,1]}},
        "cool":{"kind":"tint","values":{"color":[0,0,1,1]}}
    }}));
    let mut engine = Engine::new().unwrap();
    engine.fixture("blend", BLEND).unwrap();
    engine
        .fixture_at("tint", &library_node("tint"), None)
        .unwrap();
    (engine, graph)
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
        assert_eq!(result["mixed"][0], expected);
    }
}

#[test]
fn groups_expand_only_real_wires_and_share_dimension_constraints() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        export default class {
          static test = 'out rgb:vector3 title:string';
          execute() { return [{ rgb: [1,2,3], title: "hello" }]; }
      }"#,
        )
        .unwrap();
    engine.fixture("join", r#"
        export default class {
          static test = 'in point*?:vector3 bias:number label*?:string; out first:vector3 keys:string[]';
          execute(rows) { return rows.map(given => ({ first: given.point[0], keys: Object.keys(given) })); }
      }"#).unwrap();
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
        assert_eq!(result["j"]["keys"][0], json!(["bias", "point", "label"]));
        assert_eq!(result["j"]["first"][0], json!([1, 2, 3]));
    }
    for malformed in ["point", "point01", "point-1", "point4294967296"] {
        g.connections[0].to.port = malformed.into();
        let spec = engine.check(&g).unwrap().remove("j").unwrap();
        assert!(spec.covers(true, malformed), "{malformed}");
    }
}

#[test]
fn open_inputs_round_trip_per_group_and_are_left_free_until_connected() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "pair",
            r#"
        export default class {
          static test = 'in left*?:number right*?:number right01:number; out out:number';
          execute(rows) { return rows.map(({ left, right }) => ({ out: [...left, ...right].filter(x => x === undefined).length })); }
      }"#,
        )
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
        assert_eq!(b.groups["right"].members, ["right1", "right2"]);
        assert_eq!(compiled.run().unwrap()["b"]["out"][0], 2);
    }
    for invalid in ["fixed", "left", "right01", "gone2"] {
        restored.nodes[1].open = [invalid.to_string()].into();
        let b = &engine.check(&restored).unwrap()["b"];
        assert!(
            b.groups
                .values()
                .all(|group| !group.members.iter().any(|name| name == invalid))
        );
    }
}

#[test]
fn config_is_static_and_validated_before_callbacks() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "split",
            r#"
        export default class {
          static test = 'args enabled:boolean count:number(0,5,1) label:string mode:{"type":"choice","union":[{"type":"literal","literal":"xy"},{"type":"literal","literal":"xyz"}]}; in progress:number; out labels:string[]';
          constructor(enabled = false, count = 2, label = "name", mode = "xy") {
            Object.assign(this, { enabled, count, label, mode });
          }
          execute() {
            if (this.enabled) throw Error("deliberate");
            return [{ labels: Array.from({ length: this.count }, (_, i) => this.label + i) }];
          }
        }"#,
        )
        .unwrap();
    let config = engine.config("split").unwrap();
    assert_eq!(config.len(), 4);
    assert!(!config.contains_key("progress"));
    for (name, value, words) in [
        ("enabled", json!(1), "Enabled needs"),
        ("label", json!(false), "Label needs"),
        ("mode", json!("rgb"), "Mode needs"),
    ] {
        let err = refused(&mut engine, "split", &json!({name: value}));
        assert!(err.contains(words), "{name}: {err}");
    }
    let on = Values::from([("enabled".into(), json!(true))]);
    let err = engine
        .execute("split", &on, &Values::new())
        .unwrap_err()
        .to_string();
    assert!(err.contains("deliberate"), "{err}");
    for (count, held) in [(-1.0, 0), (1.5, 1), (6.0, 5)] {
        let config = Values::from([("count".into(), json!(count))]);
        let result = engine.execute("split", &config, &Values::new()).unwrap();
        assert_eq!(result["labels"][0].as_array().unwrap().len(), held);
    }
}

#[test]
fn rejects_malformed_definitions() {
    let mut engine = Engine::new().unwrap();
    assert!(matches!(
        engine.fixture("bad", "export default null"),
        Err(Error::Definition { .. })
    ));
    assert!(engine.config("bad").is_none());
    for (key, source) in [
        (
            "execute",
            "export default class { static test = ''; execute = 1; }",
        ),
        (
            "display",
            "export default class { static test = ''; display = {}; }",
        ),
    ] {
        engine.fixture(key, source).unwrap();
        let err = engine
            .execute(key, &Values::new(), &Values::new())
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(key) && err.contains("expected a function"),
            "{err}"
        );
    }
    assert!(matches!(engine.fixture("", ""), Err(Error::InvalidKind(_))));
}

#[test]
fn topology_errors_are_reported_without_execution() {
    let mut engine = Engine::new().unwrap();
    engine.fixture("pass", "export default class { static test = 'in i:string; out o:string'; execute() {throw Error('must not run')} }").unwrap();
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

#[test]
fn shared_outputs_are_immutable() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        let runs = 0;
        export default class {
          static test = 'out frame:record(active:boolean,pixels:vector2[])';
          execute() { performance.now(); return [{frame:{active:true,pixels:[[++runs,2]]}}]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "sink",
            r#"
        export default class {
          static test = 'in a:record(active:boolean,pixels:vector2[]) b:record(active:boolean,pixels:vector2[])';
          execute([{ a, b }]) {
            if (!Object.isFrozen(a.pixels[0]) || a !== b || !b.active) throw Error("bad input");
            return [{}];
          }
      }"#,
        )
        .unwrap();
    let g = graph(json!({"nodes":{
        "left":{"kind":"sink","inputs":{"a":"s.frame","b":"s.frame"}},
        "right":{"kind":"sink","inputs":{"a":"s.frame","b":"s.frame"}},
        "s":{"kind":"source"}
    }}));
    let mut plan = engine.compile(&g).unwrap();
    for n in 1..=3 {
        let results = plan.run().unwrap();
        assert_eq!(results["s"]["frame"][0]["pixels"], json!([[n, 2]]));
        assert!(results["left"].is_empty() && results["right"].is_empty());
    }
}

#[test]
fn checks_every_output_on_every_run_before_forwarding() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        let tick = 0;
        export default class {
          static test = 'out x:number unused:record(position:vector2)';
          execute() { performance.now(); return [{x:++tick, unused:{position:[0,tick === 2 ? "oops" : 1]}}]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "count",
            r#"
        let count = 0;
        export default class {
          static test = 'in x:number; out count:number';
          execute(rows) { return rows.map(({ x }) => ({count:++count})); }
      }"#,
        )
        .unwrap();
    let g = graph(json!({"nodes":{
        "producer":{"kind":"source"},
        "consumer":{"kind":"count","inputs":{"x":"producer.x"}}
    }}));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["consumer"]["count"][0], 1);
    let err = plan.run().unwrap_err().to_string();
    assert!(
        err.contains("producer: outputs.unused[0].position[1]: expected number"),
        "{err}"
    );
    assert_eq!(plan.run().unwrap()["consumer"]["count"][0], 2);
}

#[test]
fn rejects_missing_extra_and_non_json_outputs_even_without_wires() {
    let mut engine = Engine::new().unwrap();
    for (i, (result, message)) in [
        ("{}", "missing output"),
        ("{p:[1],q:0}", "undeclared output"),
        ("{p:[1,2]}", "expected length 1"),
        ("{p:Array(1)}", "missing array item"),
        ("{p:[NaN]}", "expected number"),
        ("{p:[Infinity]}", "expected number"),
        ("{p:[undefined]}", "expected number"),
        (
            "Promise.resolve([{p:[]}])",
            "expected a list of output records",
        ),
    ]
    .iter()
    .enumerate()
    {
        let kind = format!("bad{i}");
        let result = if result.starts_with("Promise") {
            result.to_string()
        } else {
            format!("[{result}]")
        };
        engine
            .fixture(
                &kind,
                format!(
                    r#"
            export default class {{
              static test = 'out p:vector1';
              execute() {{ return {result}; }}
          }}"#
                ),
            )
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

#[test]
fn zero_ports_still_executes_and_reports_exceptions() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "empty",
            r#"
        export default class {
          static test = '';
          execute() { throw Error("render failed"); }
      }"#,
        )
        .unwrap();
    let err = engine
        .compile(&single("empty"))
        .unwrap()
        .run()
        .unwrap_err()
        .to_string();
    assert!(err.contains("n: render failed"), "{err}");
}

#[test]
fn individual_nodes_trust_inputs_and_check_outputs() {
    let (mut engine, _) = mixer();
    let config = Values::new();
    let mut inputs = Values::from([
        ("color0".into(), json!([0, 1, 0])),
        ("color1".into(), json!([1, 1, 0, 1])),
    ]);
    assert_eq!(
        engine.execute("blend", &config, &inputs).unwrap()["mixed"][0],
        json!([0.5, 1, 0, 1])
    );
    inputs.insert("color1".into(), json!([0, "wrong", 0, 1]));
    let error = engine
        .execute("blend", &config, &inputs)
        .unwrap_err()
        .to_string();
    assert!(error.contains("outputs.mixed[0][1]"), "{error}");
    engine
        .fixture(
            "wrong",
            r#"
        export default class {
          static test = 'out tag:string';
          execute() { return [{tag:true}]; }
      }"#,
        )
        .unwrap();
    let error = engine
        .execute("wrong", &Values::new(), &Values::new())
        .unwrap_err()
        .to_string();
    assert!(error.contains("outputs.tag"), "{error}");
}

#[test]
fn ports_keep_declaration_order_independent_of_connection_order() {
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
        .fixture(
            "ordered",
            r#"
        export default class {
          z = "z";
          a = "a";
          static test = 'fields z:string a:string; in z a second:color first:color';
        }"#,
        )
        .unwrap();
    graph.nodes[0].kind = "ordered".into();
    graph.nodes[0].config.clear();
    graph.connections[0].to.port = "first".into();
    graph.connections[1].to.port = "second".into();
    let plan = engine.compile(&graph).unwrap();
    let keys = plan.interfaces()["blend"].inputs.keys().collect::<Vec<_>>();
    assert_eq!(keys, ["z", "a", "second", "first"]);
}

#[test]
fn variable_vectors_change_length_without_recompiling() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        const frames = [[], [1, 2, 3], [4], [5, "oops"], Array(1)];
        export default class {
          static test = 'out samples:{"type":"vector","items":{"type":"number"}}';
          execute() { performance.now(); return [{ samples: frames.shift() }]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "double",
            r#"
        export default class {
          static test = 'in samples:number[]; out result:number[]';
          execute(rows) { return rows.map(({ samples }) => ({ result: samples.map(x => x * 2) })); }
      }"#,
        )
        .unwrap();

    let bad = Values::from([("samples".into(), json!([1, false]))]);
    assert_eq!(
        engine.execute("double", &Values::new(), &bad).unwrap()["result"][0],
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
        assert_eq!(plan.run().unwrap()["b"]["result"][0], expected);
    }
    for message in [
        "a: outputs.samples[0][1]: expected number",
        "a: outputs.samples[0][0]: missing array item",
    ] {
        let err = plan.run().unwrap_err().to_string();
        assert!(err.contains(message), "{err}");
    }
}

#[test]
fn vector_connections_check_length_direction_and_nested_item_shapes() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        static test = 'out data:DATA';
        execute() { return [{ data: {points: [[1, 2], [3, 4]]} }]; }
    }"#;
    let sink = r#"export default class {
        static test = 'in data:DATA; out count:number';
        execute([{ data }]) { return [{ count: data.points.length }]; }
    }"#;
    let fixed = r#"{"type":"struct","fields":{"points":{"type":"array","items":{"type":"vector","items":{"type":"number"},"length":2},"length":2}}}"#;
    let variable = "record(points:vector2[])";
    engine
        .fixture("points", source.replace("DATA", fixed))
        .unwrap();
    engine
        .fixture("count", sink.replace("DATA", variable))
        .unwrap();
    let mut g = graph(json!({"nodes":{
        "a":{"kind":"points"},
        "b":{"kind":"count","inputs":{"data":"a.data"}}
    }}));
    assert_eq!(
        engine.compile(&g).unwrap().run().unwrap()["b"]["count"][0],
        2
    );
    engine
        .fixture("deep", source.replace("DATA", "record(points:vector3[])"))
        .unwrap();
    g.nodes[0].kind = "deep".into();
    assert!(matches!(
        engine.check(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    engine
        .fixture("variable", source.replace("DATA", variable))
        .unwrap();
    engine
        .fixture("fixed", sink.replace("DATA", fixed))
        .unwrap();
    g.nodes[0].kind = "variable".into();
    g.nodes[1].kind = "fixed".into();
    assert!(matches!(
        engine.compile(&g),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
}

#[test]
fn input_shapes_propagate_through_a_graph_before_execution() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture("repeat", r#"export default class {
            count = 2;
            static test = 'fields count:number; in count list:T; out repeated:T[]';
            execute(rows) { return rows.map(({ list, count }) => ({ repeated: Array(count).fill(list) })); }
        }"#)
        .unwrap();
    engine
        .fixture(
            "pass",
            r#"
        export default class {
          static test = 'in x:T; out y:T';
          execute(rows) { return rows.map(({ x }) => ({ y: x })); }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "sink",
            r#"
        export default class {
          static test = 'in x:color[]';
          execute() { return [{}]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "red",
            "export default class { static test = 'out color:color'; execute() { return [{ color: [1, 0, 0, 1] }]; } }",
        )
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
            plan.run().unwrap()["r"]["repeated"][0],
            json!([[1, 0, 0, 1], [1, 0, 0, 1]])
        );
    }
    engine
        .fixture(
            "word",
            "export default class { static test = 'out color:string'; }",
        )
        .unwrap();
    g.nodes.iter_mut().find(|node| node.id == "c").unwrap().kind = "word".into();
    assert!(
        matches!(engine.check(&g), Err(Error::Graph(GraphError::Mismatch{from,to,..}))
        if from.to_string() == "r.repeated" && to.to_string() == "end.x")
    );
}

#[test]
fn a_late_picture_is_no_fault_and_its_node_runs_again_when_it_has_come() {
    let mut engine = Engine::new().unwrap();
    let source = "import { screen, plate } from '@gemma/ui'; let tries = 0;
        export default class {
            static test = 'out tries:number';
            execute() {
                const { card } = globalThis[Symbol.for('gemma.media')];
                if (tries++ < 9) throw card.trouble('late');
                return [{ tries }];
            }
            display() { const {tries} = all().outputs[0] ?? {}; return plate(screen(tries == null ? null : 'here', {width:480, height:100})); }
        };";
    engine.fixture("shy", source).unwrap();
    let mut live = engine.live(&single("shy")).unwrap();
    let ids = ["n".to_owned()];
    let mut cards = vec![];
    while live.results().get("n").is_none_or(|n| n["tries"].is_null()) {
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        let mut frame = look(&mut live, &ids, None);
        cards.push(frame.displays.remove("n").unwrap());
    }
    assert_eq!(live.results()["n"]["tries"][0], 10);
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

const CLOCK: &str = "export default class {
    static test = 'out n:number on:boolean';
    execute() { const n = globalThis.now = Math.round(performance.now() / 100); return [{ n, on: n === 3 }]; }
}";
const COUNT: &str = "export default class {
    static test = 'in a:number b:number; out a:number b:number runs:number';
    runs = 0;
    execute([{ a, b }]) { return [{ a, b, runs: ++this.runs }]; }
}";

fn late_node(execute: &str) -> LiveGraph {
    let shy = format!(
        "let tries = 0;
        export default class {{
        static test = 'in n:number on:boolean; out n:number hits:number runs:number';
        hits = 0;
        runs = 0;
        execute([{{ n, on }}]) {{
            const {{ card }} = globalThis[Symbol.for('gemma.media')];
            {execute}
            return [{{ n, hits: this.hits += Number(on), runs: ++this.runs }}];
        }}
    }}"
    );
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [("clock", CLOCK), ("shy", &shy), ("count", COUNT)] {
        engine.fixture(kind, source).unwrap();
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

#[test]
fn a_run_that_the_card_keeps_waiting_never_happened_and_all_others_go_on() {
    let mut live = late_node("if (n > 1 && globalThis.now < 5) throw card.trouble('late');");
    let ids = ["shy", "count"].map(String::from);
    let shown = [[0, 0], [1, 0], [1, 0], [1, 0], [1, 0], [5, 0], [6, 0]];
    for (tick, [n, hits]) in shown.into_iter().enumerate() {
        let time = Duration::from_millis(100 * tick as u64);
        live.advance_to(time, 1).unwrap();
        live.refresh_at(&ids, time).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let runs = if tick < 2 { tick + 1 } else { 2.max(tick - 2) };
        let results = live.results();
        assert_eq!(
            crate::common::row(&results["shy"]),
            json!({"n": n, "hits": hits, "runs": runs}),
            "{tick}"
        );
        assert_eq!(
            crate::common::row(&results["count"]),
            json!({"a": n, "b": tick, "runs": tick + 1})
        );
    }
}

#[test]
fn what_the_card_has_proven_for_a_list_stays_known_whatever_was_there_before() {
    let source = "const proofs = new Map();
        export default class {
            static test = 'in from:number count:number; out count:number';
            execute([{ from, count }]) {
            const { card } = globalThis[Symbol.for('gemma.media')];
            setImmediate(() => Bun.gc(true));
            for (let i = from; i < from + count; i++) {
                const known = proofs.get(i)?.deref(), proof = known ?? { i };
                card.needs(proof);
                proofs.set(i, new WeakRef(proof));
                if (!known) throw card.trouble('late');
            }
            return [{ count }];
        }
        }";
    let mut engine = Engine::new().unwrap();
    engine.fixture("list", source).unwrap();
    let pair = "export default class {
        from = 0;
        count = 0;
        static test = 'fields from:number count:number; in from count; out from:number count:number';
        execute(rows) { return rows.map(({ from, count }) => ({ from, count })); }
    }";
    engine.fixture("pair", pair).unwrap();
    let list = |from: u32, count: u32| {
        let settings = json!({"from": from, "count": count});
        graph(json!({
            "nodes": {
                "pair": {"kind": "pair", "values": settings},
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
        assert_eq!(live.results()["n"]["count"][0], count);
    }
}

#[test]
fn what_the_card_has_proven_for_pictures_that_a_node_reads_stays_known_too() {
    let many = "const proofs = new Map();
        export default class {
            static test = 'out images:texture[]';
            execute() {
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
            return [{ images: Array.from({ length: 20 }, (_, i) => ({ width: 1, height: 1, data: numbers(i) })) }];
        }
        }";
    let read = "export default class {
        static test = 'in images:texture[]; out bytes:number';
        execute(rows) { return rows.map(({ images }) => ({ bytes: images.reduce((sum, { data }) => sum + data.length, 0) })); }
    }";
    let mut engine = Engine::new().unwrap();
    engine.fixture("many", many).unwrap();
    engine.fixture("read", read).unwrap();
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
    assert_eq!(live.results()["read"]["bytes"][0], 80);
}

#[test]
fn a_step_with_a_late_node_leaves_no_trace_until_it_is_whole() {
    let mut live = late_node("if (n === 1 && ++tries < 3) throw card.trouble('late');");
    assert_eq!(live.step().unwrap().tick, Some(0));
    for _ in 0..2 {
        assert!(matches!(live.step(), Err(Error::Late(why)) if why.contains("still at work")));
    }
    assert_eq!(live.step().unwrap().tick, Some(1));
    let ids = ["shy", "count"].map(String::from);
    live.refresh_at(&ids, Duration::from_millis(100)).unwrap();
    assert_eq!(
        json!(live.results()),
        json!({"shy": {"n": [1], "hits": [0], "runs": [2]}, "count": {"a": [1], "b": [1], "runs": [2]}})
    );
}
#[test]
fn every_picture_fits_every_picture_port_and_reads_in_every_format() {
    let mut engine = Engine::new().unwrap();
    let make = "export default class {
        static test = 'out list:texture';
        execute() { return Object.entries({ rgba8: [255, 128, 0, 51], rgba16f: [2, 0.25, -1, 1], r8: [51], r32f: [0.25], rg32f: [0.25, -3] })
            .map(([format, samples]) => ({ list: { width: 1, height: 1, data: (format === 'rgba16f' ? Float16Array : format.endsWith('32f') ? Float32Array : Uint8Array).from(samples) } })); }
    }";
    let read = "const show = image => Object.entries({ rgba8: Uint8Array, rgba16f: Float16Array, r8: Uint8Array, r32f: Float32Array, rg32f: Float32Array })
        .map(([format, List]) => {
            const list = globalThis[Symbol.for('gemma.media')].pixelsAs(image, format);
            return list.constructor === List && Array.from(list, n => Math.round(1000 * n) / 1000).join();
        }).join(' ');
    export default class {
        static test = 'in image:texture; out text:string';
        execute(rows) { return rows.map(({ image }) => ({ text: show(image) })); }
        display() { return gp.text(all().inputs.map(({ image: one }) => {
            const data = glance(one)?.data ?? [];
            return data.constructor.name + ' ' + Array.from(data, n => Math.round(1000 * n) / 1000).join();
        }).join(' ')); }
    }";
    engine.fixture("make", make).unwrap();
    engine.fixture("read", read).unwrap();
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

#[test]
fn a_checked_value_passes_through_a_node_without_a_copy() {
    let mut engine = Engine::new().unwrap();
    let list = "record(id:string,at:vector2)[]";
    for (kind, source) in [
        (
            "source",
            "export default class {
                static test = 'out list:LIST';
                execute() { return [{ list: [{ id: 'a', at: [1, 2] }, { id: 'b', at: [3, 4] }] }]; }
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
            export default class {
                edit = 'none';
                static test = 'fields edit:string; in edit list:LIST; out list:RESULT';
                execute(rows) { return rows.map(({ list, edit }) => ({ list: edits[edit](list) })); }
            }",
        ),
        (
            "compare",
            "export default class {
                static test = 'in a:LIST b:LIST; out list:boolean items:boolean frozen:boolean';
                execute(rows) { return rows.map(({ a, b }) => ({
                    list: a === b, items: b.every(item => a.includes(item)),
                    frozen: [b, b[0], b[0].at].every(Object.isFrozen),
                })); }
            }",
        ),
    ] {
        let source = source.replace("LIST", list);
        if kind == "pass" {
            let narrow = r#"{"type":"array","items":{"type":"struct","fields":{"id":{"type":"literal","literal":"a"},"at":{"type":"vector","items":{"type":"number"},"length":2}}}}"#;
            engine.fixture("narrow", source.replace("RESULT", narrow)).unwrap();
        }
        let source = source.replace("RESULT", list);
        engine.fixture(kind, source).unwrap();
    }
    let mut run = |edit: &str| {
        let g = graph(json!({"nodes":{
            "s":{"kind":"source"},
            "p":{"kind":if edit == "narrow" {"narrow"} else {"pass"},"inputs":{"list":"s.list"},"values":{"edit":edit}},
            "c":{"kind":"compare","inputs":{"a":"s.list","b":"p.list"}}
        }}));
        engine.compile(&g)?.run()
    };
    for (edit, same) in [("none", true), ("turned", false)] {
        assert_eq!(
            crate::common::row(&run(edit).unwrap()["c"]),
            json!({"list": same, "items": true, "frozen": true})
        );
    }
    for (edit, message) in [
        ("id", "p: outputs.list[0][2].id: expected string, got 3"),
        (
            "length",
            "p: outputs.list[0][1].at: expected length 2, got 3",
        ),
        ("missing", "p: outputs.list[0][1]: missing at"),
        ("narrow", "p: outputs.list[0][1].id: expected literal \"a\""),
    ] {
        let error = run(edit).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn a_long_list_of_scalars_is_checked_once_and_still_has_to_fit() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default class {
                static test = 'out list:number[]';
                execute() { return [{ list: Array.from({ length: 1000 }, (_, i) => i) }]; }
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
            export default class {
                edit = 'none';
                static test = 'fields edit:string; in edit list:number[]; out list:RESULT';
                execute(rows) { return rows.map(({ list, edit }) => ({ list: edits[edit](list) })); }
            }",
        ),
        (
            "compare",
            "export default class {
                static test = 'in a:number[] b:unknown[]; out same:boolean equal:boolean';
                execute(rows) { return rows.map(({ a, b }) => ({
                    same: a === b, equal: a.length === b.length && a.every((n, i) => n === b[i]),
                })); }
            }",
        ),
    ] {
        if kind == "pass" {
            for (name, output) in [
                ("pass", "number[]"),
                ("words", "string[]"),
                ("short", r#"{"type":"array","items":{"type":"number"},"length":999}"#),
                ("fixed", r#"{"type":"array","items":{"type":"number"},"length":1000}"#),
            ] {
                engine.fixture(name, source.replace("RESULT", output)).unwrap();
            }
        } else {
            engine.fixture(kind, source).unwrap();
        }
    }
    let mut run = |edit: &str, length: u32| {
        let g = graph(json!({"nodes":{
            "s":{"kind":"source"},
            "c":{"kind":"compare","inputs":{"a":"s.list","b":"p.list"}},
            "p":{
                "kind":match (edit,length) {
                    ("words", _) => "words",
                    (_,999) => "short",
                    (_,1000) => "fixed",
                    _ => "pass",
                },
                "inputs":{"list":"s.list"},
                "values":{"edit":edit}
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
            crate::common::row(&run(edit, length).unwrap()["c"]),
            json!({"same": same, "equal": true})
        );
    }
    for (edit, length, message) in [
        ("none", 999, "list[0]: expected length 999, got 1000"),
        ("longer", 1000, "list[0]: expected length 1000, got 1001"),
        ("text", 0, "list[0][700]: expected number, got string"),
        ("infinite", 0, "list[0][999]: expected number, got Infinity"),
        (
            "undefined",
            0,
            "list[0][999]: expected number, got undefined",
        ),
        ("words", 0, "list[0][0]: expected string, got 0"),
        ("write", 0, "readonly"),
    ] {
        let error = run(edit, length).unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
    let late = "export default class {
        static test = 'in list:number[]; out last:number';
        execute([{ list }]) {
            if (Math.round(performance.now() / 1000 / delta()) === 5) list[900] = -1;
            return [{ last: list[900] }];
        }
    }";
    engine.fixture("late", late).unwrap();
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

#[test]
fn a_scalar_operation_keeps_a_vector_distinct_from_a_batch_of_numbers() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        static test = 'out size:vector2 width:number';
        execute() { return [{ size: [12, 6], width: 12 }, { size: [2, 8], width: 6 }]; }
    }"#;
    let step = r#"export default class {
        static test = 'in n:number; out half:number';
        execute(rows) { return rows.map(({ n }) => ({ half: n / 2 })); }
    }"#;
    let fit = r#"export default class {
        static test = 'in gap:number|vector2; out gap:number|vector2';
        execute(rows) { return rows; }
    }"#;
    let copy = r#"export default class {
        static test = 'in gap:T; out gap:T';
        execute(rows) { return rows; }
    }"#;
    engine.fixture("copy", copy).unwrap();
    for (name, code) in [("source", source), ("step", step), ("fit", fit)] {
        engine.fixture(name, code).unwrap();
    }
    for (port, expected) in [("size", json!([[6, 3], [1, 4]])), ("width", json!([6, 3]))] {
        let g = graph(json!({"nodes":{
            "s":{"kind":"source"},
            "n":{"kind":"step","inputs":{"n":format!("s.{port}")}},
            "f":{"kind":"fit","inputs":{"gap":"n.half"}},
            "c":{"kind":"copy","inputs":{"gap":"n.half"}}
        }}));
        let mut plan = engine.compile(&g).unwrap();
        let result = plan.run().unwrap();
        assert_eq!(result["f"]["gap"], expected, "{port}");
        assert_eq!(result["c"]["gap"], result["n"]["half"], "{port}");
    }
}

#[test]
fn a_vector_or_a_record_gives_one_place() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        static test = 'out flat:vector2 deep:vector3 site:record(position:vector3)';
        execute() { return [{ flat: [1,2], deep: [3,4,5], site: { position: [6,7,8] } }]; }
    }"#;
    let count = r#"
    export default class {
        static test = 'in items:points(position:number|vector2|vector3)|(number|vector2|vector3|record(position:number|vector2|vector3))[]; out count:number';
        execute([{ items }]) { return [{ count: items.length }]; }
    }"#;
    engine.fixture("source", source).unwrap();
    engine.fixture("count", count).unwrap();
    for port in ["flat", "deep", "site"] {
        let g = graph(json!({"nodes":{"s":{"kind":"source"},
            "n":{"kind":"count","inputs":{"items":format!("s.{port}")}}}}));
        let mut plan = engine.compile(&g).unwrap();
        let values = plan.run().unwrap();
        assert_eq!(values["n"]["count"], json!([1]), "{port}");
    }
}

#[test]
fn a_list_first_in_a_union_keeps_point_columns_intact() {
    let mut engine = Engine::new().unwrap();
    let source = r#"import { number, points, array, struct, union } from "@gemma/core/internal.ts";
        import { fromRecord, take } from "@gemma/graphics/pass.ts";
        export default class {
            static test = 'out intact:boolean';
            execute() {
                const fields = { x: number() }, columns = points(fields);
                const rows = array(struct(fields)), either = union(rows, columns);
                return [{ intact: [4, 1000].every(length => {
                    const data = fromRecord(columns, { length, x: new Float64Array(length) });
                    const list = take(rows, data, "data");
                    const page = take(struct({ list: either }), { list }, "page");
                    return take(either, data, "data") === data && page.list === data;
                }) }];
            }
        }"#;
    engine.fixture("probe", source).unwrap();
    let empty = Values::new();
    let result = engine.execute("probe", &empty, &empty).unwrap();
    assert_eq!(result["intact"][0], true);
}

#[tokio::test]
async fn a_point_table_stays_packed_inside_an_output_array() {
    let mut engine = Engine::new().unwrap();
    let source = r#"import { vector, points, array, struct } from "@gemma/core/internal.ts";
        import { fromRecord, take } from "@gemma/graphics/pass.ts";
        const fields = { position: vector(3) }, columns = points(fields);
        export default class {
            static test = 'fields count:number; in count; out intact:boolean list:points(position:vector3) loose:unknown';
            count = 1;
            execute([{ count }]) {
                const data = fromRecord(columns, { length: 1000, position: Float64Array.from({ length: 3000 }, (_, i) => i) });
                const rows = take(array(array(struct(fields))), [data], "outputs.list");
                const intact = take(array(columns), rows, "input")[0] === data;
                return Array(count).fill({ intact, list: data, loose: data });
            }
        }"#;
    engine.fixture("probe", source).unwrap();
    engine.register("pick", library_node("pick")).await.unwrap();
    engine.fixture("first", library_node("first")).unwrap();
    for (port, count) in [("list", 1), ("loose", 2)] {
        let g = graph(json!({"nodes":{
            "s":{"kind":"probe","values":{"count":count}},
            "p":{"kind":"pick","inputs":{"data":format!("s.{port}")},"values":{"picks":[
                {"port":"spot","path":[true,"position"],"type":"any","lists":0}
            ]}},
            "read":{"kind":"first","inputs":{"a":"p.value0"}}
        }}));
        let result = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(result["s"]["intact"][0], true);
        let tables = result["p"]["value0"].as_array().unwrap();
        assert_eq!(tables.len(), count);
        for positions in tables {
            assert_eq!(positions.as_array().unwrap().len(), 1000);
            assert_eq!(positions[999], json!([2997, 2998, 2999]));
        }
    }
}

#[test]
fn spreading_points_preserves_unchanged_columns() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "source",
            "export default class {
                length = 0;
                sparse = false;
                static test = 'fields length:number sparse:boolean; in length sparse; out list:record(position:vector3,size?:number,id:string)[]';
                execute(rows) { return rows.map(({ length, sparse }) => ({ list: Array.from({ length }, (_, i) =>
                    ({ position: [i, 0, -i], ...!(sparse && i % 2) && { size: i / 4 }, id: 'p' + i })) })); }
            }",
        ),
        (
            "move",
            r#"export default class {
                static test = 'in list:points(position:vector3); out list:points(position:vector3)';
                execute([{ list }]) {
                    const position = list.position.slice();
                    for (let i = 0; i < position.length; i += 3) position[i] += 1;
                    return [{ list: { ...list, position } }];
                }
            }"#,
        ),
        (
            "compare",
            "import { equalValues } from '@gemma/core/internal.ts';
            export default class {
                static test = 'in a:points(position:vector3,size?:number) b:points(position:vector3); out same:string[]';
                execute(rows) { return rows.map(({ a, b }) => ({ same: Object.keys(a).filter(name => name !== 'length' && equalValues(a[name], b[name])) })); }
            }",
        ),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    for (length, sparse) in [(3, false), (1000, false), (1000, true)] {
        let config = json!({"length": length, "sparse": sparse});
        let g = graph(json!({"nodes":{
            "s":{"kind":"source","values":config},
            "m":{"kind":"move","inputs":{"list":"s.list"}},
            "n":{"kind":"move","inputs":{"list":"m.list"}},
            "c":{"kind":"compare","inputs":{"a":"m.list","b":"n.list"}}
        }}));
        let found = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(found["c"]["same"][0], json!(["size", "id"]));
        let (mut given, moved) = (json!(found["s"]["list"][0]), json!(found["n"]["list"][0]));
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

#[test]
fn points_travel_inside_a_struct() {
    let mut engine = Engine::new().unwrap();
    let source = "export default class {
        static test = 'out thing:record(dots:points(position:vector3))';
        execute() { return [{ thing: {
        dots: { length: 1000, position: Float64Array.from({ length: 3000 }, (_, i) => i) },
    } }]; }
    }";
    let reader = "export default class {
        static test = 'in thing:record(dots:points(position:vector3)); out sum:number length:number';
        execute(rows) { return rows.map(({ thing: { dots } }) => ({ length: dots.length, sum: dots.position.reduce((a, b) => a + b) })); }
    }";
    for (kind, code) in [("source", source), ("reader", reader)] {
        engine.fixture(kind, code).unwrap();
    }
    let g = graph(json!({"nodes":{
        "s":{"kind":"source"},
        "r":{"kind":"reader","inputs":{"thing":"s.thing"}}
    }}));
    let found = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(
        crate::common::row(&found["r"]),
        json!({"length": 1000, "sum": 4498500})
    );
}

#[test]
fn a_wrong_item_is_named_in_a_list_of_any_length() {
    let mut engine = Engine::new().unwrap();
    let source = "export default class {
            length = 0;
            static test = 'fields length:number; in length; out list:LIST';
            execute([{ length }]) {
                const list = Array.from({ length }, (_, i) => i);
                delete list[2];
                return [{ list }];
            }
        }";
    engine
        .fixture("tuple", source.replace("LIST", "vector3"))
        .unwrap();
    engine
        .fixture("array", source.replace("LIST", "number[]"))
        .unwrap();
    for (length, kind) in [(3, "array"), (3, "tuple"), (1000, "array")] {
        let config = json!({"length": length});
        let g = graph(json!({"nodes":{"s":{"kind":kind,"values":config}}}));
        let error = engine.compile(&g).unwrap().run().unwrap_err().to_string();
        assert!(
            error.contains("list[0][2]: missing array item"),
            "{config}: {error}"
        );
    }
    let source = "
        const round = { id: 5, tags: [] };
        round.deep = round;
        const kinds = {
            gappy: [i => i % 2 ? { id: i } : { id: i, hue: [i, 0, 1] },
                { id: NaN }, { id: 5, hue: [1, 2] }, { id: 5, more: ':2' }, { hue: [1, 2, 3] }, null],
            open: [i => ({ id: i, hue: i % 2 ? undefined : [i, 0, 1] })],
            nullable: [i => ({ at: i % 2 ? null : [i, 1], kind: 'dot' }),
                { at: 'x', kind: 'dot' }, { at: null, kind: 'box' }, { at: [1, Infinity], kind: 'line' }],
            nested: [i => ({ place: { x: i }, tags: Array(i % 3).fill('a') }),
                { place: { x: 1, y: 2 }, tags: [] }, { place: { x: 1 }, tags: ['a', 1] }, { place: new Map(), tags: [] }],
            loose: [i => ({ id: i, tags: Array(i % 3).fill('a'), deep: [{ i }] }),
                { id: 5, tags: [NaN], deep: [] }, { id: () => 1, tags: [], deep: [] }, undefined, round],
        };
        export default class {
            kind = 'gappy';
            count = 0;
            wrong = 0;
            static test = 'fields kind:string count:number wrong:number; in kind count wrong; out list:LIST';
            execute([{ kind, count, wrong }]) {
                const [item, ...others] = kinds[kind], list = Array.from({ length: count }, (_, i) => item(i));
                if (wrong) list[5] = others[wrong - 1];
                return [{ list }];
            }
        }";
    let kinds = source.split_once("export default").unwrap().0;
    let each = format!(
        "{kinds} export default class {{
            kind = 'gappy';
            wrong = 0;
            static test = 'fields kind:string wrong:number; in kind wrong i:number; out item:ITEM';
            execute(rows) {{ return rows.map(({{ i, kind, wrong }}) => {{
                const [item, ...others] = kinds[kind];
                return {{ item: wrong && i === 5 ? others[wrong - 1] : item(i) }};
            }});
            }}
        }}"
    );
    let count = "export default class {
        count = 0;
        static test = 'fields count:number; in count; out list:number';
        execute([{ count }]) { return Array.from({ length: count }, (_, list) => ({ list })); }
    }";
    engine.fixture("count", count).unwrap();
    let gappy = "record(id:number,hue?:vector3)";
    for (kind, faults, item) in [
        ("gappy", 5, gappy),
        ("open", 0, gappy),
        (
            "nullable",
            3,
            r#"{"type":"struct","fields":{"at":{"type":"vector","items":{"type":"number"},"length":2,"nullable":true},"kind":{"type":"choice","union":[{"type":"literal","literal":"dot"},{"type":"literal","literal":"line"}]}}}"#,
        ),
        ("nested", 3, "record(place:record(x:number),tags:string[])"),
        ("loose", 4, "unknown"),
    ] {
        let list = if kind == "nullable" {
            format!(r#"{{"type":"array","items":{item}}}"#)
        } else {
            format!("{item}[]")
        };
        let scalar = format!("{kind}Each");
        engine.fixture(&scalar, each.replace("ITEM", item)).unwrap();
        engine.fixture(kind, source.replace("LIST", &list)).unwrap();
        for (wrong, each) in (0..=faults).flat_map(|wrong| [(wrong, false), (wrong, true)]) {
            let mut run = |count: usize| {
                let config = json!({"kind": kind, "count": count, "wrong": wrong});
                let g = if each {
                    json!({"nodes":{
                        "c":{"kind":"count","values":{"count":count}},
                        "s":{
                            "kind":scalar,
                            "inputs":{"i":"c.list"},
                            "values":{"kind":kind,"wrong":wrong}
                        }
                    }})
                } else {
                    json!({"nodes":{"s":{"kind":kind,"values":config}}})
                };
                let found = engine.compile(&graph(g)).unwrap().run();
                let port = ["list", "item"][usize::from(each)];
                found
                    .map(|found| {
                        let column = &found["s"][port];
                        let list = if each { column } else { &column[0] };
                        list.as_array().unwrap()[..10].to_vec()
                    })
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
                    let gap = (kind, wrong) == ("gappy", 5);
                    assert!(wrong == 0 || gap && list[5].is_null(), "{kind} {wrong}");
                }
                Err(error) => {
                    let named = error.contains("list[5]")
                        || error.contains("Item 5")
                        || error.contains("[5]");
                    assert!(wrong > 0 && named, "{kind} {wrong}: {error}");
                }
            }
            for count in [80, 1000] {
                assert_eq!(run(count), short, "{count} times {kind} {wrong}");
            }
        }
    }
}

#[test]
fn live_edits_preserve_unaffected_caches_and_refresh_hidden_consumers() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        let calls = 0;
        export default class {
          value = 0;
          static test = 'fields value:number; in value; out out:number calls:number';
          execute(rows) { return rows.map(({ value }) => ({out: value, calls: ++calls})); }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "consumer",
            r#"
        let calls = 0;
        export default class {
          static test = 'in x:number; out out:number calls:number';
          execute(rows) { return rows.map(({ x }) => ({out: x, calls: ++calls})); }
      }"#,
        )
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
    assert_eq!(live.results()["c"]["calls"][0], 1);
    let all = ["a".into(), "b".into(), "c".into()];
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["a"]["calls"][0], 1);
    assert_eq!(live.results()["b"]["calls"][0], 2);
    assert_eq!(live.results()["c"]["calls"][0], 1);

    g.nodes[0].config.insert("value".into(), json!(42));
    live.update(&g).unwrap();
    live.refresh(&all[..2]).unwrap();
    assert_eq!(live.results()["a"]["calls"][0], 3);
    assert_eq!(live.results()["b"]["calls"][0], 2);
    assert!(!live.results().contains_key("c"));
    live.refresh(&preview).unwrap();
    assert_eq!(live.results()["c"]["out"][0], 42);
    assert_eq!(live.results()["c"]["calls"][0], 2);

    g.connections[0].from.node = "b".into();
    live.update(&g).unwrap();
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["c"]["out"][0], 0);
    assert_eq!(live.results()["c"]["calls"][0], 3);
    assert_eq!(live.results()["b"]["calls"][0], 2);
    g.connections[0].from.port = "missing".into();
    live.update(&g).unwrap();
    live.refresh(&all).unwrap();
    assert_eq!(live.results()["c"]["calls"][0], 4);
}

#[test]
fn edits_of_a_sleeping_graph_run_only_what_they_change() {
    let mut engine = Engine::new().unwrap();
    for kind in ["source", "consumer"] {
        let source = r#"let calls = 0;
            export default class {
                value = 1;
                static test = 'fields value:number; in value x:number; out out:number report:string';
                execute([{ x, value }]) {
                    const out = value + (x ?? 0);
                    return [{ out, report: out + " after " + ++calls }];
                }
            }"#;
        engine.fixture(kind, source).unwrap();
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

#[test]
fn live_clock_is_shared_and_only_changed_ports_wake_consumers() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "clock",
            r#"
        let calls = 0;
        export default class {
          static test = 'out fixed:vector1 tick:vector1 timing:vector2';
          execute([given]) {
            let wrote = false;
            try { given.more = 1; wrote = true; } catch {}
            if (wrote) throw Error("mutable inputs");
            return [{fixed: [7], tick: [++calls], timing: [performance.now(), performance.now()]}];
          }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "read",
            r#"
        let calls = 0;
        export default class {
          static test = 'in x:vector1; out calls:number x:number';
          execute(rows) { return rows.map(({ x }) => ({calls: ++calls, x: x[0]})); }
      }"#,
        )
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
    assert_eq!(live.results()["t"]["timing"][0], json!([0, 0]));
    assert_eq!(live.results()["other"]["timing"][0], json!([0, 0]));
    let fixed = live.results()["fixed"].clone();
    let count = live.results()["changing"]["calls"][0].clone();
    assert!(live.refresh(&ids).unwrap());
    assert_eq!(live.results()["t"]["timing"][0], json!([1, 1]));
    assert_eq!(live.results()["other"]["timing"][0], json!([1, 1]));
    assert_eq!(live.results()["fixed"], fixed);
    assert_ne!(live.results()["changing"]["calls"][0], count);
    assert!(live.refresh(&[]).unwrap());
    assert!(live.results().is_empty());
    assert!(live.refresh(&ids[..2]).unwrap());
    assert_eq!(live.results()["changing"]["x"][0], 7);
}

#[tokio::test]
async fn live_output_failure_clears_only_its_branch_and_recovers_next_frame() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        export default class {
          static test = 'out samples:number[]';
          execute() { return [{samples: Array(performance.now() + 1).fill(0)}]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "bad",
            r#"
        export default class {
          static test = 'in samples:number[]; out out:number[]';
          execute(rows) { return rows.map(({ samples }) => ({out: samples.length === 2 ? ["two"] : samples})); }
      }"#,
        )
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
    assert_eq!(live.results()["r"]["repeated"][0], json!([0, 0]));
    assert!(live.refresh(&ids).unwrap());
    assert!(live.errors()["b"].starts_with("outputs.out[0][0]: expected number"));
    assert!(live.results()["r"]["repeated"][0].is_null());
    assert_eq!(live.results()["good"]["repeated"][0], json!([0, 0, 0, 0]));
    assert!(live.refresh(&ids).unwrap());
    assert!(live.errors().is_empty());
    assert_eq!(
        live.results()["r"]["repeated"][0],
        json!([0, 0, 0, 0, 0, 0])
    );
}

#[tokio::test]
async fn open_sinks_also_demand_their_hidden_inputs() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("oscillator", library_node("oscillator"))
        .await
        .unwrap();
    engine
        .fixture(
            "sink",
            r#"
        export default class {
          static test = 'in a:number b:number';
          execute([{ a, b }]) { if (a === null || b !== null) throw Error("sink ran"); return [{}]; }
      }"#,
        )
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

#[test]
fn clocks_work_outside_the_editor() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        static test = 'out now:number';
        execute() { return [{now: performance.now()}]; }
    }"#;
    engine.fixture("clock", source).unwrap();
    assert_eq!(
        engine
            .execute("clock", &Values::new(), &Values::new())
            .unwrap()["now"][0],
        0
    );
    let mut plan = engine.compile(&single("clock")).unwrap();
    assert_eq!(plan.run().unwrap()["n"]["now"][0], 0);
    assert_eq!(plan.run().unwrap()["n"]["now"][0], 1000. / 120.);
}

#[test]
fn interrupting_a_slow_frame_allows_the_next_config_to_run() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let started = folder.path().real().unwrap().join("started");
    let slow = r#"
        import { writeFileSync } from "node:fs";
        export default class {
          slow = true;
          static test = 'fields slow:boolean; in slow; out ok:boolean';
          execute([{ slow }]) {
            if (slow) writeFileSync("STARTED", "");
            while (slow) Bun.sleepSync(1);
            return [{ok: !slow}];
          }
      }"#;
    let slow = slow.replace("STARTED", &started.to_str().unwrap().replace('\\', "/"));
    let mut engine = Engine::new().unwrap();
    engine.fixture("slow", slow).unwrap();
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
    assert_eq!(live.results()["n"]["ok"][0], true);
}

#[tokio::test]
async fn a_vector_waits_for_all_its_numbers() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("vector", library_node("vector"))
        .await
        .unwrap();
    for (input, expected) in [
        (json!({"in0": -1.5}), json!([-1.5, 0])),
        (json!({"in0": -1.5, "in1": null}), json!(null)),
        (
            json!({"in0": 1, "in1": 2, "in2": 3, "in3": 4}),
            json!([1, 2, 3, 4]),
        ),
    ] {
        let values = serde_json::from_value(input).unwrap();
        let result = engine.execute("vector", &Values::new(), &values).unwrap();
        assert_eq!(result["value"][0], expected);
    }
}

#[tokio::test]
async fn a_list_keeps_gaps_and_the_union_of_its_rows() {
    let mut engine = Engine::new().unwrap();
    engine.register("list", library_node("list")).await.unwrap();
    engine.fixture("s", r#"export default class {
        static test = 'out n:number none:number text:string mixed:number|string pair:vector2 list:number[]';
        execute() { return [{ n: 2, none: null, text: "hi", mixed: 1, pair: [3, 4], list: [5, 6] }]; }
    }"#).unwrap();
    let mut plan = engine.live(&Graph::default()).unwrap();
    for (ports, expected) in [
        (&[][..], json!([])),
        (&[(2, "text"), (10, "n")], json!(["hi", 2])),
        (
            &[(0, "mixed"), (1, "none"), (2, "text")],
            json!([1, null, "hi"]),
        ),
        (&[(0, "pair"), (1, "list")], json!([[3, 4], [5, 6]])),
    ] {
        let wires = ports
            .iter()
            .map(|(i, port)| wire(["s", port, "l", &format!("in{i}")]));
        let graph = wired(json!({"s":{"kind":"s"},"l":{"kind":"list"}}), wires);
        plan.update(&graph).unwrap();
        plan.refresh(&["l".into()]).unwrap();
        assert!(plan.errors().is_empty(), "{:?}", plan.errors());
        assert_eq!(plan.results()["l"]["value"][0], expected);
        if ports.len() == 3 {
            let items = Shape::Union {
                union: vec![Shape::Number, Shape::String],
            };
            assert_eq!(
                plan.interfaces()["l"].outputs["value"],
                Shape::array(items, None)
            );
        }
    }
}

#[test]
fn ports_from_code_keep_their_own_values() {
    let engine = Engine::new().unwrap();
    let source = r#"export default class {
              static test = 'fields gain:number bias:number name:string; in PORTS; out told:string';
              gain = 1;
              bias = 1;
              name = "none";
              execute([given]) { return [{ told: JSON.stringify(given) }]; }
            }"#;
    let mut plan = engine.live(&Graph::default()).unwrap();
    for (kind, text, gain, told) in [
        ("original", "gain bias", json!(3), r#"{"gain":3,"bias":1}"#),
        (
            "named",
            "name gain",
            json!(3),
            r#"{"name":"none","gain":3}"#,
        ),
        ("bias", "bias", json!(3), r#"{"bias":1}"#),
        ("gain", "gain", json!("much"), r#"{"gain":1}"#),
    ] {
        plan.fixture(kind, source.replace("PORTS", text)).unwrap();
        let mut g = single(kind);
        g.nodes[0].config.insert("gain".into(), gain);
        plan.update(&g).unwrap();
        plan.refresh(&["n".into()]).unwrap();
        assert_eq!(plan.results()["n"]["told"][0], told);
    }
}

#[test]
fn failed_nodes_keep_their_arguments_and_can_be_reset() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        static test = 'args columns:string[]; out count:number';
        constructor(columns = ["a"]) { this.columns = columns; }
        execute() {
            if (!this.columns.length) throw Error("A column needs a name");
            return [{ count: this.columns.length }];
        }
    }"#;
    engine.fixture_at("table", source, None).unwrap();
    let mut g = single("table");
    g.nodes[0].args.insert("columns".into(), json!([]));
    let ids = ["n".to_owned()];
    let mut live = engine.live(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.interfaces()["n"].args["columns"], json!([]));
    let frame = look(&mut live, &ids, None);
    assert!(live.errors()["n"].contains("A column needs a name"));
    assert!(frame.displays["n"]["error"].is_null());
    g.nodes[0].args.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["n"]["count"][0], 1);
    assert!(live.errors().is_empty());
}

#[test]
fn an_execution_error_marks_the_source_without_replacing_it() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        code = "ok";
        static test = 'fields code:{"type":"string","language":"javascript"}; in code';
        execute([{ code }]) { if (code !== "ok") throw { message: "Unknown name", place: [2, 3] }; return [{}]; }
    }"#;
    engine.fixture_at("source", source, None).unwrap();
    let mut g = single("source");
    let ids = ["n".to_owned()];
    let mut live = engine.live(&g).unwrap();
    for text in ["so\n  bad", "ok"] {
        g.nodes[0].config.insert("code".into(), text.into());
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.interfaces()["n"].config["code"], text);
        let frame = look(&mut live, &ids, None);
        let error = &frame.displays["n"]["code_error"];
        if text == "ok" {
            assert!(error.is_null());
        } else {
            assert_eq!(*error, json!({"message": "Unknown name", "place": [2, 3]}));
        }
    }
}

#[tokio::test]
async fn open_and_null_ports_run_in_standalone_compiled_and_live_graphs() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        export default class {
          static test = 'out samples:number[] active:boolean';
          execute() {
            const now = performance.now();
            if (now === 0) return [{ samples: null, active: null }];
            return [{ samples: now % 2 ? [now] : null, active: true }];
          }
      }"#,
        )
        .unwrap();
    engine
        .register("repeat", library_node("repeat"))
        .await
        .unwrap();
    engine
        .fixture(
            "read",
            r#"
        export default class {
          static test = 'in x:number[] open:number[] active:boolean; out n:number active:boolean';
          execute([{ x, open, active }]) {
            if (open !== null) throw Error("unwired socket");
            return [{ n: x === null ? -1 : x.length, active }];
          }
      }"#,
        )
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
        crate::common::row(
            &engine
                .execute("read", &Values::new(), &Values::new())
                .unwrap()
        ),
        expected[0]
    );
    let mut plan = engine.compile(&g).unwrap();
    for value in &expected {
        let results = plan.run().unwrap();
        assert_eq!(&crate::common::row(&results["n"]), value);
        assert_eq!(results["r"]["repeated"][0].is_null(), value["n"] == -1);
    }
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    for value in expected {
        assert!(live.refresh(&["n".into()]).unwrap());
        assert!(live.errors().is_empty());
        assert_eq!(crate::common::row(&live.results()["n"]), value);
    }
}

#[test]
fn display_tracks_input_reads_and_binds_the_requested_port_before_and_after_execution() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "source",
            r#"
        export default class {
          static test = 'out first:number vector:vector2';
          execute() {
            const now = performance.now();
            return [{first:12,vector:now===1?null:[now,2]}];
          }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "view",
            r#"import { plugged } from "@gemma/core/internal.ts";
        export default class {
          gain = 2;
          static test = 'fields gain:number; in gain pos:vector2; out scaled:vector2';
          display(given) {
            if (!Object.isFrozen(given) || !Object.isFrozen(given.pos)) throw Error("mutable");
            return gp.text([plugged("pos"), given.pos?.[0] ?? "empty"].join("/"))
                .child(gp.text(given.gain).edit("gain"));
          }
          execute([{ pos, gain }]) { return [{ scaled: pos?.map(v => v*gain) ?? null }]; }
        }"#,
        )
        .unwrap();
    let mut g = graph(json!({
        "ticks":1000,
        "nodes":{"s":{"kind":"source"},"v":{"kind":"view","inputs":{"pos":"s.vector"}}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["v".into()];
    let before = look(&mut live, &ids, None).displays;
    assert_eq!(before["v"]["card"]["root"]["text"], "true/empty");
    assert_eq!(
        before["v"]["card"]["root"]["children"][0]["edit"]["binding"],
        "gain"
    );
    for label in ["true/0", "true/empty", "true/2"] {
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
    assert_eq!(frame.displays["v"]["card"]["root"]["text"], "false/empty");
}

#[test]
fn wire_inspection_samples_an_offscreen_output_once_per_tick() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "ticker",
            r#"
        let calls = 0;
        export default class {
          static test = 'out calls:number';
          execute() { return [{ calls: performance.now() < 0 ? null : ++calls }]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "reader",
            r#"
        export default class {
          static test = 'in value:number; out echo:number';
          display() { const {echo} = all().outputs[0] ?? {}; return gp.text(echo); }
          execute(rows) { return rows.map(({ value }) => ({ echo: value })); }
      }"#,
        )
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

#[test]
fn wire_flow_tracks_null_per_output_even_without_preview_bindings() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "values",
            r#"
        export default class {
            static test = 'out x:number flag:boolean text:string';
            execute() {
                return [{ x: performance.now() % 2 ? null : 0, flag: false, text: "" }];
            }
        }
    "#,
        )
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

#[test]
fn wire_samples_count_what_is_large() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "values",
            r#"
        export default class {
          static test = 'out empty:number text:string list:number[] sound:sound';
          execute() { return [{
            empty: null, text: "one\ntwo", list: Array.from({length:1000}, (_,i) => i),
            sound: {rate:48000, samples:new Float32Array(800)}
          }]; }
      }"#,
        )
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

#[test]
fn display_errors_are_local_and_the_other_cards_keep_updating() {
    let limit = std::time::Duration::from_secs(2);
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), limit).unwrap();
    engine
        .fixture(
            "meter",
            r#"
        let calls = 0;
        export default class {
          static test = 'out unused:number level:number';
          display() { return gp.text(++calls); }
          execute() { return [{unused:42, level:performance.now()}]; }
      }"#,
        )
        .unwrap();
    engine
        .fixture(
            "bad",
            r#"
        export default class {
          static test = '';
          display() {return gp.text("x").edit("missing")}
          execute() {return [{}]}
      }"#,
        )
        .unwrap();
    let g = graph(json!({"ticks":1000,"nodes":{"b":{"kind":"bad"},"p":{"kind":"meter"}}}));
    let mut live = engine.live(&g).unwrap();
    let ids = ["p".into(), "b".into()];
    look(&mut live, &ids, None);
    for tick in 0..3 {
        live.step().unwrap();
        let frame = look(&mut live, &ids, None);
        assert!(frame.errors.is_empty());
        assert!(
            frame.displays["b"]["error"]
                .as_str()
                .unwrap()
                .contains("missing")
        );
        assert_eq!(
            frame.displays["p"]["card"]["root"]["text"],
            (tick + 2).to_string()
        );
    }
}

#[test]
fn node_names_are_display_metadata_and_fall_back_to_the_registration_key() {
    let mut engine = Engine::new().unwrap();
    let source = "export default class { static test = ''; }";
    engine.fixture("plain", source).unwrap();
    assert_eq!(engine.name("plain"), Some("plain"));
    for bad in ["42", "null", "'   '"] {
        assert!(
            engine
                .fixture(
                    "named",
                    format!("export default class {{ static test = ''; static meta = {{ name: {bad} }}; }}")
                )
                .is_err()
        );
    }
    engine
        .fixture(
            "named",
            "export default class { static test = ''; static meta = { name: 'Linear Blend' }; }",
        )
        .unwrap();
    assert_eq!(engine.name("named"), Some("Linear Blend"));
    assert!(engine.config("named").unwrap().is_empty());
    let live = engine.live(&single("named")).unwrap();
    assert_eq!(live.name("named"), Some("Linear Blend"));
}

#[test]
fn a_node_tells_which_words_name_its_choices() {
    let mut engine = Engine::new().unwrap();
    let source = r#"export default class {
        mood = "Calm";
        way = "Loud";
        size = 1;
        voice = "Low";
        static test = 'fields mood:{"type":"choice","union":[{"type":"literal","literal":"Calm"},{"type":"literal","literal":"Loud"}]} way:{"type":"choice","union":[{"type":"literal","literal":"Loud"},{"type":"literal","literal":"Left"}]} size:number voice:{"type":"choice","union":[{"type":"literal","literal":"Loud"},{"type":"literal","literal":"Low"}]}; in mood way size voice';
    }"#;
    engine.fixture("moods", source).unwrap();
    let choices = json!({
        "Loud": {"voice": "Loud", "mood": "Loud", "way": "Loud"}, "Low": {"voice": "Low"},
        "Calm": {"mood": "Calm"}, "Left": {"way": "Left"}
    });
    assert_eq!(json!(engine.metadata("moods").unwrap().choices), choices);
}

#[test]
fn a_box_can_align_both_ports() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "aligned",
            r#"
        export default class {
          static test = 'in x:vector2; out x:vector2';
          display() { const {x} = all().outputs[0] ?? {};
            const ends = { input: "x", output: "x", at: 0.25, add: true };
            return gp.text(x).ports(ends);
          }
          execute() { return [{ x: [1, 2] }]; }
      }"#,
        )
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

#[test]
fn invalid_anchors_only_affect_the_display() {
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
            export default class {{
              static test = 'in x:number; out x:number';
              display() {{ return gp.row().children([{parts}]); }}
              execute() {{ return [{{ x: 0 }}]; }}
          }}"#
        );
        let mut engine = Engine::new().unwrap();
        engine.fixture(kind, &code).unwrap();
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

#[test]
fn minimal_modules_get_defaults_while_explicit_contracts_remain_checked() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture("empty", "export default class { static test = ''; }")
        .unwrap();
    let empty = Values::new();
    let interface = engine.resolve("empty", &empty).unwrap();
    assert!(
        interface.inputs.is_empty() && interface.outputs.is_empty() && interface.config.is_empty()
    );
    assert!(engine.execute("empty", &empty, &empty).unwrap().is_empty());
    engine
        .fixture(
            "own",
            r#"export default class {
        metadata = { by: "someone" };
        [Symbol("mine")] = 1;
        get output() { return 2; }
        a = 3;
        static test = 'fields a:number; in a; out b:number';
        execute([{ a }]) { return [{ b: a * 2 }]; }
    }"#,
        )
        .unwrap();
    assert_eq!(engine.execute("own", &empty, &empty).unwrap()["b"][0], 6);
    engine
        .fixture(
            "stub",
            r#"export default class {
        message = "hello";
        number = 1;
        enabled = true;
        static test = 'fields message:string number:number enabled:boolean; in message number enabled; out p:number';
    }"#,
        )
        .unwrap();
    assert!(engine.execute("stub", &empty, &empty).unwrap()["p"][0].is_null());
    assert!(engine.metadata("stub").unwrap().icon.starts_with("<svg"));
    for source in [
        "export default class { static test = ''; static meta = { tags: [2] }; }",
        "export default class { static test = ''; static meta = { description: false }; }",
        "export default class { static test = ''; static meta = { accent: 'xyz' }; }",
        "export default class { static test = ''; static meta = { icon: {} }; }",
        "export default class { static test = ''; static meta = { icon: 'camera' }; }",
        "export default class { static test = ''; static meta = { icon: 'camera.svg' }; }",
        "export default class { static test = ''; static meta = { icon: 'T' }; }",
    ] {
        assert!(engine.fixture("bad", source).is_err(), "{source}");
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
            json!({"nodes":{"n":{"kind":"text","values":{"text":text}}}}),
        ))
        .unwrap();
    for _ in 0..3 {
        assert_eq!(plan.run().unwrap()["n"]["text"][0], text);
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
            let result = outputs.map(|outputs| outputs["result"][0].as_f64().unwrap());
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
        let value = outputs.map_err(|error| error.to_string())?["result"][0].as_f64();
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
        assert!(spec.inputs.contains_key("a"));
        assert!(spec.inputs.contains_key("b"));
        assert_eq!(spec.values["op"], op);
        assert!(spec.args.is_empty());
    }
}

#[test]
fn live_exceptions_publish_null_on_every_port_and_keep_the_original_stack() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "bad",
            r#"
        interface Both { a: number; b: string }
        function broken(): Both { throw new RangeError("outside bounds"); }
        export default class {
            static test = 'out a:number b:string';
            execute() { return [broken()]; }
            display() { throw new Error("also a display error"); }
        }
    "#,
        )
        .unwrap();
    engine
        .fixture(
            "reader",
            r#"
        export default class {
            static test = 'in a:number b:string; out result:boolean';
            execute(rows) { return rows.map(({ a, b }) => ({ result: a === null && b === null })); }
        }
    "#,
        )
        .unwrap();
    let g = graph(json!({"nodes":{
        "bad":{"kind":"bad"},
        "reader":{"kind":"reader","inputs":{"a":"bad.a","b":"bad.b"}}
    }}));
    let ids = ["bad".into(), "reader".into()];
    let mut live = engine.live(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["reader"]["result"][0], true);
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

#[test]
fn runaway_editor_callbacks_are_isolated_and_recover_after_an_edit() {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.ts"),
        std::time::Duration::from_millis(100),
    )
    .unwrap();
    engine
        .fixture(
            "slow",
            r#"
        export default class {
            slow = true;
            static test = 'fields slow:boolean; in slow; out a:number';
            execute([{ slow }]) { while(slow) {} return [{a:3}]; }
            display({ slow }) { while(slow) Bun.sleepSync(1); return gp.div(); }
        }"#,
        )
        .unwrap();
    let mut g = graph(
        json!({"nodes":{"bad":{"kind":"slow"},"ok":{"kind":"slow","values":{"slow":false}}}}),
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
    assert_eq!(live.results()["ok"]["a"][0], 3);
    assert!(live.results()["bad"]["a"][0].is_null());
    g.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["bad"]["a"][0], 3);
}

#[test]
fn execute_receives_null_and_returns_a_named_struct_even_with_one_output() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "scale",
            r#"
        let calls = 0;
        export default class {
            gain = 2;
            static test = 'fields gain:number; in x:number gain; out point:record(point:number,calls:number)';
            execute([given]) {
                const point = given.x === null ? -1 : given.x * given.gain;
                return [{ point: { point, calls: ++calls } }];
            }
        }
    "#,
        )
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
            engine.execute("scale", &empty, &inputs).unwrap()["point"][0],
            expected
        );
    }
    let mut plan = engine.compile(&single("scale")).unwrap();
    assert_eq!(
        plan.run().unwrap()["n"]["point"][0],
        json!({"point":-1,"calls":5})
    );
}

#[test]
fn authoring_errors_suggest_a_fix_at_the_offending_field() {
    let mut engine = Engine::new().unwrap();
    for (kind, body, message) in [
        (
            "raw",
            "static test = 'out x:number'; execute() { return [1]; }",
            "expected an output record",
        ),
        (
            "type",
            "static test = 'out x:number'; execute() { return [{ x: 'oops' }]; }",
            "outputs.x",
        ),
    ] {
        engine
            .fixture(kind, format!("export default class {{ {body} }}"))
            .unwrap();
        let err = engine
            .execute(kind, &Values::new(), &Values::new())
            .unwrap_err();
        assert!(err.to_string().contains(message), "{err}");
    }
}

fn counted() -> (Engine, Graph) {
    let mut engine = Engine::for_editor(
        include_str!("../src/prelude.ts"),
        std::time::Duration::from_secs(2),
    )
    .unwrap();
    for (kind, source) in [
        (
            "source",
            r#"export default class {
                n = 2;
                die = false;
                static test = 'fields n:number die:boolean; in n die; out v:number[] runs:number';
                runs = 0;
                execute([{ die, n }]) { performance.now();
                    if (die) process.exit(3);
                    return [{v:Array(n).fill(n), runs:++this.runs}];
                }
                display() { const {runs} = all().outputs[0] ?? {}; return gp.text(runs); }
            }"#,
        ),
        (
            "pass",
            r#"export default class {
                static test = 'in v:number[]; out v:number[]';
                execute(rows) { performance.now(); return rows; }
                display({v}) { return gp.text(JSON.stringify(v)); }
            }"#,
        ),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let graph = graph(json!({"nodes":{
        "a":{"kind":"source"},
        "b":{"kind":"pass","inputs":{"v":"a.v"}},
        "other":{"kind":"source"}
    }}));
    (engine, graph)
}

#[test]
fn partial_plans_reach_every_presenter_and_survive_a_crash() {
    let (engine, mut g) = counted();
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
        assert_eq!(shown, json!(vec![n; n]).to_string());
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

const DOUBLE: &str = "export default class {
    static test = 'in n:number; out n:number';
    execute(rows) { return rows.map(({ n }) => ({ n: n === null ? null : n * 2 })); }
}";

#[test]
fn uncertain_values_are_checked_where_they_arrive() {
    let mut engine = Engine::new().unwrap();
    engine.fixture("double", DOUBLE).unwrap();
    let wrong = "N needs a number, but text arrived.";
    for (i, (value, expected, error)) in [
        (json!(3), json!([6]), None),
        (json!("x"), json!([null]), Some(wrong)),
        (json!([1, 2]), json!([2, 4]), None),
        (json!(null), json!([null]), None),
    ]
    .into_iter()
    .enumerate()
    {
        let kind = format!("source{i}");
        let source = format!(
            "export default class {{ static test = 'out x:unknown'; execute() {{ return [{{ x: {value} }}]; }} }}"
        );
        engine.fixture_at(&kind, &source, None).unwrap();
        let g = graph(json!({"nodes":{
            "s":{"kind":kind},
            "d":{"kind":"double","inputs":{"n":"s.x"}}
        }}));
        let mut plan = engine.compile(&g).unwrap();
        let result = plan.run().unwrap();
        assert_eq!(result["d"]["n"], expected, "{value}");
        let warnings = plan.warned();
        if let Some(message) = error {
            assert!(
                warnings
                    .iter()
                    .any(|(_, warning)| warning.contains(message)),
                "{value}: {warnings:?}"
            );
        } else {
            assert!(warnings.is_empty(), "{warnings:?}");
        }
    }
    let strict = r#"{"type":"struct","fields":{"x":{"type":"array","items":{"type":"number"}}}}"#;
    let values = json!([5, "foo", 7]);
    let single = json!([[5], null, [7]]);
    let points = json!([[1, 2], [3, 4]]);
    let line = json!([points]);
    let mixed = json!([5, "foo", "bar", true, 7]);
    let numbers = json!([5, null, null, 1, 7]);
    let list = json!([[3, 5]]);
    let items = json!([3, 5]);
    let records = json!([{"x":[2,3]}, {"x":[2,null]}]);
    let kept = json!([{"x":[2,3]}, null]);
    let gaps = "record(x:number[])";
    for (i, (source, input, values, expected)) in [
        ("unknown", "number", &mixed, &numbers),
        ("unknown", "unknown", &list, &items),
        ("number|number[]", "unknown", &list, &items),
        ("unknown", "T", &list, &list),
        ("unknown", "unknown[]", &list, &list),
        ("unknown", "vector2", &list, &list),
        ("unknown", "number[]", &values, &single),
        ("number|string", "number[]", &values, &single),
        ("vector2|vector3", "vector2[]", &points, &line),
        (gaps, strict, &records, &kept),
        ("unknown", strict, &records, &kept),
        (gaps, gaps, &records, &records),
    ]
    .into_iter()
    .enumerate()
    {
        let from = format!("batch{i}");
        let to = format!("receive{i}");
        let batch = format!(
            "export default class {{ static test = 'out x:{source}'; execute() {{ return {values}.map(x => ({{x}})); }} }}"
        );
        let receive = format!(
            "export default class {{ static test = 'in x:{input}; out x:unknown'; execute(rows) {{ return rows; }} }}"
        );
        engine.fixture_at(&from, &batch, None).unwrap();
        engine.fixture_at(&to, &receive, None).unwrap();
        let g = graph(json!({"nodes":{
            "s":{"kind":from},
            "d":{"kind":to,"inputs":{"x":"s.x"}}
        }}));
        let mut plan = engine.compile(&g).unwrap();
        let result = plan.run().unwrap();
        let warnings = plan.warned();
        assert_eq!(
            &result["d"]["x"], expected,
            "{source} to {input}: {warnings:?}"
        );
        if expected.get(1).is_some_and(Value::is_null) {
            assert!(
                warnings
                    .iter()
                    .any(|(_, warning)| warning.starts_with("Row 2:")),
                "{warnings:?}"
            );
        } else {
            assert!(warnings.is_empty(), "{warnings:?}");
        }
    }
}

#[test]
fn a_port_says_what_it_does_whatever_kind_of_port_it_is() {
    let mut engine = Engine::new().unwrap();
    let node = r#"export default class {
        radius = 20;
        static test = 'fields radius:number; in radius image:unknown map?:unknown item*?:unknown quiet:unknown; out image:unknown';
    }"#;
    let mut signature = crate::fixture::signature(node).unwrap();
    for (key, help) in [
        ("radius", "How far it spreads."),
        ("image", "The picture to soften."),
        ("map", "Where it spreads."),
        ("item", "One more."),
    ] {
        signature.inputs[key].help = Some(help.into());
    }
    signature.outputs["image"].help = Some("The soft picture.".into());
    engine
        .register_signed_at("blur", node, None, Some(&signature))
        .unwrap();
    let words = engine.resolve("blur", &Values::new()).unwrap();
    assert_eq!(words.words(true, "radius"), Some("How far it spreads."));
    assert_eq!(words.words(true, "image"), Some("The picture to soften."));
    assert_eq!(words.words(true, "map"), Some("Where it spreads."));
    assert_eq!(words.words(true, "item12"), Some("One more."));
    assert_eq!(words.words(true, "quiet"), None);
    assert_eq!(words.words(false, "image"), Some("The soft picture."));
    assert_eq!(words.role("map"), gemma::Role::Optional);
    assert_eq!(words.locals["radius"], 20);
}

#[test]
fn class_keeps_memory_until_its_arguments_change() {
    let mut engine =
        Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap();
    engine
        .fixture(
            "count",
            r#"export default class {
              static test = 'args start:number; fields amount:number; in amount; out total:number';
              constructor(start = 0) { this.start = this.n = start }
              amount = 1;
              execute(given) { return given.map(({amount}) => ({ total: this.n += amount })) }
              display() { return gp.text(String(this.n)) }
            }"#,
        )
        .unwrap();
    let mut g = single("count");
    let mut live = engine.live(&g).unwrap();
    for (amount, start, total) in [(1, None, 1), (2, None, 3), (2, Some(7), 9), (3, None, 3)] {
        g.nodes[0].config.insert("amount".into(), json!(amount));
        g.nodes[0].args.clear();
        if let Some(value) = start {
            g.nodes[0].args.insert("start".into(), json!(value));
        }
        live.update(&g).unwrap();
        live.refresh(&["n".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(live.results()["n"]["total"], json!([total]));
        let frame =
            live.prepare_preview(&["n".into()], None, false)(&mut gemma::Presenter::default())
                .unwrap();
        assert_eq!(
            frame.displays["n"]["card"]["root"]["text"],
            total.to_string(),
            "{:?}",
            frame.displays
        );
    }
}

#[test]
fn a_circle_that_adds_a_list_at_each_step_names_the_node() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "again",
            r#"export default class {
        static test = 'in value:T; out result:T[]';
    }"#,
        )
        .unwrap();
    let mut g = single("again");
    g.connections.push(wire(["n", "result", "n", "value"]));
    let error = engine.compile(&g).err().unwrap().to_string();
    assert!(
        error.contains("Circular port dependency in n.") && error.contains("level of nesting"),
        "{error}"
    );
}

#[test]
fn class_pairs_columns_after_expanding_and_collecting_arrays() {
    let mut engine = Engine::new().unwrap();
    engine.fixture(
        "batch",
        r#"export default class {
            static test = 'in item:number other:number together:number[]; out items:number[] value:number seen:number[]';
            execute(rows) {
                if (rows[0].together === null) return [[2, 4], [], null, [8]].map((items, i) =>
                    ({ items, value: i, seen: [] }));
                return rows.map(({item, other, together}) => ({items: [item, other], value: 0, seen: together}));
            }
        }"#,
    ).unwrap();
    let graph = graph(json!({"nodes": {
        "a":{"kind":"batch"},
        "b":{"kind":"batch","inputs":{"item":"a.items","other":"a.value","together":"a.value"}}
    }}));
    let mut live = engine.live(&graph).unwrap();
    live.refresh(&["b".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(
        live.results()["b"]["items"],
        json!([[2, 0], [4, 1], [null, 2], [8, 3]])
    );
    assert_eq!(live.results()["b"]["seen"][0], json!([0, 1, 2, 3]));
}

#[test]
fn edited_fields_keep_memory_and_stay_out_of_the_inputs() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "local",
            r#"export default class {
        static test = 'fields side:string amounts:number(,7)[] n?:number; in x?:number; out side:string total:number missing:boolean';
        side = "left";
        amounts = [2];
        total = 0;
        execute([row]) {
            if (Object.keys(row).join() !== "x" || "absent" in this) throw "Unexpected field";
            return [{ side: this.side, total: this.total += this.amounts[0], missing: this.n === undefined }];
        }
    }"#,
        )
        .unwrap();
    let mut graph = single("local");
    let mut live = engine.live(&graph).unwrap();
    for (values, side, total) in [
        (
            json!({"side":"right","amounts":[42],"absent":20}),
            "right",
            7,
        ),
        (json!({"side":"top","amounts":[3]}), "top", 10),
        (json!({"side":7,"amounts":{}}), "left", 12),
        (json!({"side":"more","amounts":[5],"n":9}), "more", 17),
        (json!({}), "left", 19),
    ] {
        graph.nodes[0].config = serde_json::from_value(values).unwrap();
        live.update(&graph).unwrap();
        let spec = &live.interfaces()["n"];
        assert_eq!(spec.inputs.len(), 1);
        assert!(spec.inputs.contains_key("x"));
        assert_eq!(spec.refused.len(), if total == 12 { 2 } else { 0 });
        live.refresh(&["n".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(live.results()["n"]["side"], json!([side]));
        assert_eq!(live.results()["n"]["total"], json!([total]));
        assert_eq!(
            live.results()["n"]["missing"],
            json!([!graph.nodes[0].config.contains_key("n")])
        );
    }
}

#[test]
fn a_growing_input_uses_its_initial_list_until_the_project_names_rows() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "layers",
            r#"export default class {
        static test = 'fields layer:number[]; in layer*:number; out result:number[]';
        layer = [1,2,3];
        execute([{ layer }]) { return [{result:layer}]; }
    }"#,
        )
        .unwrap();
    let mut graph = single("layers");
    let mut result =
        |graph: &Graph| engine.compile(graph).unwrap().run().unwrap()["n"]["result"].clone();
    assert_eq!(result(&graph), json!([[1, 2, 3]]));
    graph.nodes[0].config.insert("layer1".into(), json!(5));
    assert_eq!(result(&graph), json!([[5]]));
    graph.nodes[0].open.insert("layer2".into());
    assert_eq!(result(&graph), json!([[5, 3]]));
    let mut live = engine.live(&graph).unwrap();
    live.step().unwrap();
    graph.nodes[0].config.insert("layer1".into(), json!(7));
    live.update(&graph).unwrap();
    live.refresh(&["n".into()]).unwrap();
    assert_eq!(live.results()["n"]["result"], json!([[7, 3]]));
}

#[test]
fn class_keeps_the_current_field_under_a_cable_and_resets_to_the_initial_value() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "field",
            r#"export default class {
        x = 4;
        static test = 'fields x:number(,10); in x; out value:number field:number';
        execute([{x}]) {
            const field = this.x;
            if (x === 4) this.x = 7;
            return [{value: x, field}];
        }
    }"#,
        )
        .unwrap();
    let mut g = graph(json!({"nodes": {
        "n":{"kind":"field","values":{"x":30},"inputs":{"x":"s.value"}},
        "s":{"kind":"field"}
    }}));
    let mut live = engine.live(&g).unwrap();
    for (value, field) in [(4, 10), (7, 7), (4, 4)] {
        live.update(&g).unwrap();
        live.step().unwrap();
        live.refresh(&["n".into()]).unwrap();
        assert_eq!(live.results()["n"]["value"], json!([value]));
        assert_eq!(live.results()["n"]["field"], json!([field]));
        if g.connections.is_empty() {
            g.nodes[0].config.clear();
        }
        g.connections.clear();
    }
}

#[test]
fn class_observes_an_empty_input_growing_inside_a_row() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "rows",
            r#"export default class {
        static test = 'in x?:number; out items:number[] count:number';
        execute(rows) {
            if (!rows.length || rows[0].x !== undefined) return [{items: [], count: rows.length}];
            delta();
            const items = this.started ? [1,2,3] : [];
            this.started = true;
            return [{items, count: 0}];
        }
    }"#,
        )
        .unwrap();
    let g = graph(json!({"nodes": {
        "s":{"kind":"rows"},
        "n":{"kind":"rows","inputs":{"x":"s.items"}}
    }}));
    let mut live = engine.live(&g).unwrap();
    for (ms, count) in [(0, 0), (9, 3)] {
        let time = Duration::from_millis(ms);
        live.advance_to(time, 1).unwrap();
        live.refresh_at(&["n".into()], time).unwrap();
        assert_eq!(live.results()["n"]["count"], json!([count]));
    }
}
