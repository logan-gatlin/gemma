use crate::common::library_node;
use crate::shown::look;
use gemma::{Engine, Graph, Values};
use serde_json::{Value, json};

async fn library(names: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for name in names {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
}

fn feed(g: &mut Graph, node: &str, values: &[(&str, Value)]) {
    for (port, value) in values {
        let id = format!("{node}-{port}");
        g.nodes.push(
            serde_json::from_value(json!({"id":id,"kind":"fixed","config":{"value":value}}))
                .unwrap(),
        );
        g.connections.push(
            serde_json::from_value(
                json!({"from":{"node":id,"port":"value"},"to":{"node":node,"port":port}}),
            )
            .unwrap(),
        );
    }
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|&(a, out, b, input)| {
            json!({
                "from": {"node":a, "port":out}, "to": {"node":b, "port":input}
            })
        })
        .collect();
    serde_json::from_value(json!({"simulation_hz":1000,"nodes":nodes,"connections":wires})).unwrap()
}

#[tokio::test]
async fn unwired_locals_are_checked_and_wired_null_is_never_a_fallback() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "gain",
            r#"export default {
        inputs: {factor: input(number(), 2), mode: input(choice("x","y"), "x")},
        outputs: {result: number()},
        execute: ({inputs}) => ({result: inputs.factor})
    }"#,
        )
        .await
        .unwrap();
    assert_eq!(engine.config("gain").unwrap()["factor"], 2);
    let config = Values::from([("factor".into(), json!(7))]);
    for (values, expected) in [
        (Values::new(), json!(7)),
        (Values::from([("factor".into(), json!(11))]), json!(11)),
        (Values::from([("factor".into(), Value::Null)]), Value::Null),
    ] {
        assert_eq!(
            engine.execute("gain", &config, &values).unwrap()["result"],
            expected
        );
    }
    assert!(
        engine
            .resolve("gain", &Values::from([("mode".into(), json!("z"))]))
            .is_err()
    );
    engine
        .register("empty", "export default {outputs:{value:number()}}")
        .await
        .unwrap();
    let mut g = graph(
        json!([{"id":"a","kind":"empty"},{"id":"b","kind":"gain","config":{"factor":7}}]),
        &[("a", "value", "b", "factor")],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["b".to_string()];
    let frame = look(&mut live, &ids, None);
    assert!(frame.displays["b"]["driven"]["factor"].is_null());
    assert_eq!(
        frame.displays["b"]["widgets"][1]["widget"]["type"],
        "select"
    );
    live.refresh(&ids).unwrap();
    assert!(live.results()["b"]["result"].is_null());
    g.connections.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["b"]["result"], 7);
}

#[tokio::test]
async fn local_union_accepts_more_than_the_type_of_its_default() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "selector",
            r#"export default {
        inputs: { index: input(union(number(), boolean()), 0) },
        outputs: { value: number() },
        execute: ({inputs}) => ({value: Number(inputs.index)})
    }"#,
        )
        .await
        .unwrap();
    let config = Values::from([("index".into(), json!(true))]);
    assert_eq!(
        engine.execute("selector", &config, &Values::new()).unwrap()["value"],
        1
    );
}

#[tokio::test]
async fn component_wires_overlay_whole_color_and_disconnect_independently() {
    let mut engine = library(&["tint", "number"]).await;
    let mut g = graph(
        json!([
            {"id":"src","kind":"tint","config":{"color":[0.7,0.3,0.1]}},
            {"id":"red","kind":"number","config":{"value":0.1}},
            {"id":"out","kind":"tint","config":{"color":[0.2,0.4,0.6]}},
            {"id":"blue","kind":"number","config":{"value":0.9}}
        ]),
        &[
            ("red", "value", "out", "color.r"),
            ("blue", "value", "out", "color.b"),
            ("src", "color", "out", "color"),
        ],
    );
    let expected = json!([0.1, 0.3, 0.9]);
    let result = engine.compile(&g).unwrap().run().unwrap();
    assert_eq!(result["out"]["color"], expected);
    let mut live = engine.live(&g).unwrap();
    let ids = ["out".to_string()];
    live.refresh(&ids).unwrap();
    let frame = look(&mut live, &ids, None);
    assert_eq!(frame.displays["out"]["driven"]["color"], expected);
    assert_eq!(
        frame.displays["out"]["masked"]["color"],
        json!([true, false, true])
    );
    for color in [
        json!([0.1, 0.4, 0.9]),
        json!([0.1, 0.4, 0.6]),
        json!([0.2, 0.4, 0.6]),
    ] {
        g.connections.pop();
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["out"]["color"], color);
    }
}

#[tokio::test]
async fn wired_switch_index_uses_visible_positions_after_removal() {
    let mut engine = library(&["switch", "toggle", "fixed"]).await;
    let mut g = graph(
        json!([
            {"id":"flag","kind":"toggle","config":{"value":true}},
            {"id":"s","kind":"switch","config":{"index":"case1","choices":[null,null,null]},
             "input_groups":{"case":{"members":[1,2],"next":3}}}
        ]),
        &[("flag", "value", "s", "index")],
    );
    feed(&mut g, "s", &[("case1", json!(20)), ("case2", json!(30))]);
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["s"]["value"], 30);
    g.connections.remove(0);
    assert_eq!(engine.compile(&g).unwrap().run().unwrap()["s"]["value"], 20);
}

#[tokio::test]
async fn switch_takes_true_false_and_whole_numbers_as_an_index() {
    let mut engine = library(&["switch"]).await;
    let options = Values::from([("choices".into(), json!([null, null, null]))]);
    for (index, value) in [
        (json!(false), json!("ms")),
        (json!(true), json!("s")),
        (json!(1), json!("s")),
        (json!(2), json!("min")),
        (json!(3), Value::Null),
        (json!(0.5), Value::Null),
        (Value::Null, Value::Null),
    ] {
        let inputs = Values::from([
            ("index".into(), index),
            ("case0".into(), json!("ms")),
            ("case1".into(), json!("s")),
            ("case2".into(), json!("min")),
        ]);
        assert_eq!(
            engine.execute("switch", &options, &inputs).unwrap()["value"],
            value
        );
    }
}

#[tokio::test]
async fn hold_keeps_its_sample_when_either_cable_is_removed() {
    for first in [0, 1] {
        let engine = library(&["number", "toggle", "hold"]).await;
        let mut g = graph(
            json!([
                {"id":"n","kind":"number","config":{"value":42}},
                {"id":"gate","kind":"toggle","config":{"value":true}},
                {"id":"h","kind":"hold"}
            ]),
            &[
                ("n", "value", "h", "value"),
                ("gate", "value", "h", "enabled"),
            ],
        );
        let ids = ["h".into()];
        let mut live = engine.live(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 42);
        let value = g.connections[0].clone();
        for index in [first, 0] {
            let removed = g.connections.remove(index);
            live.update(&g).unwrap();
            live.refresh(&ids).unwrap();
            assert!(live.errors().is_empty());
            assert_eq!(live.results()["h"]["value"], 42, "removed {:?}", removed.to);
        }
        g.nodes[0].config.insert("value".into(), json!(17));
        g.connections.push(value);
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 42);
        g.nodes[2].config.insert("enabled".into(), json!(true));
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 17);

        g.nodes[2].config.insert("enabled".into(), json!(false));
        let mut cable = g.connections.pop().unwrap();
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.results()["h"]["value"], 17);
        cable.from.node = "gate".into();
        g.connections.push(cable);
        live.update(&g).unwrap();
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty());
        assert!(live.results()["h"]["value"].is_null());
    }
}

#[tokio::test]
async fn color_opacity_slider_reaches_both_stops_and_gray_keeps_its_hue() {
    let engine = library(&["color"]).await;
    let g = graph(
        json!([
            {"id":"on","kind":"color","config":{"alpha":true,"opacity":0.6}}
        ]),
        &[],
    );
    let mut live = engine.live(&g).unwrap();
    live.refresh(&["on".into()]).unwrap();
    let mut slide = |x: f64| {
        live.ui_action("on", "slideOpacity", &json!({"gesture":"drag","x":x}))
            .unwrap()
    };
    for x in [0., 0.5, 1.] {
        assert_eq!(slide(x)["opacity"], x);
    }
    let gray = live
        .ui_action("on", "type", &json!({"text":"#808080"}))
        .unwrap();
    assert_eq!((&gray["hue"], &gray["saturation"]), (&json!(30), &json!(0)));
}

#[tokio::test]
async fn color_has_one_output_and_preserves_opacity_while_disabled() {
    let mut engine = library(&["color"]).await;
    let mut g = graph(
        json!([{"id":"c","kind":"color","config":{"hue":480,"opacity":0.25}}]),
        &[],
    );
    for alpha in [false, true, false, true] {
        g.nodes[0].config.insert("alpha".into(), json!(alpha));
        let mut plan = engine.compile(&g).unwrap();
        let spec = &plan.interfaces()["c"];
        assert_eq!(spec.unused.contains("opacity"), !alpha);
        assert_eq!(spec.outputs.len(), 1);
        let expected = if alpha {
            json!([0, 1, 0, 0.25])
        } else {
            json!([0, 1, 0])
        };
        assert_eq!(plan.run().unwrap()["c"]["color"], expected);
    }
}

#[tokio::test]
async fn null_overrides_do_not_become_zero_or_restore_the_local_value() {
    let mut engine = library(&["tint", "switch", "mix", "trig"]).await;
    let blank = Values::new();
    for (kind, inputs, output) in [
        ("tint", json!({"color.r":null}), "color"),
        ("switch", json!({"index":false,"case0":null}), "value"),
        ("mix", json!({"in0":[1,0,0],"weights":null}), "mean"),
        ("trig", json!({"value":90,"function":null}), "value"),
    ] {
        let inputs = serde_json::from_value(inputs).unwrap();
        assert_eq!(
            engine.execute(kind, &blank, &inputs).unwrap()[output],
            Value::Null,
            "{kind}"
        );
    }
}
