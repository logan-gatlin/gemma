use crate::common::{graph, library_node, node_path, refused};
use crate::hand::Hand;
use crate::shown::look;
use gemma::{Engine, Values};
use serde_json::{Value, json};

async fn library(names: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for name in names {
        engine.register(name, library_node(name)).await.unwrap();
    }
    engine
}

#[tokio::test]
async fn unwired_locals_are_checked_and_wired_null_is_never_a_fallback() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "gain",
            r#"export default {
        inputs: { factor: input(number(), 2), mode: input(choice("x","y"), "x") },
        outputs: {result: number()},
        execute: ({ factor }) => ({result: factor})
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
    assert_ne!(refused(&mut engine, "gain", &json!({"mode": "z"})), "");
    engine
        .register("empty", "export default {outputs:{value:number()}}")
        .await
        .unwrap();
    let mut g = graph(json!({
        "a":{"kind":"empty"},
        "b":{"kind":"gain","settings":{"factor":7},"inputs":{"factor":"a.value"}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["b".to_string()];
    let frame = look(&mut live, &ids, None);
    assert!(frame.displays["b"]["driven"]["factor"].is_null());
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
        execute: ({ index }) => ({value: Number(index)})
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
async fn wired_switch_index_uses_visible_positions_after_removal() {
    let mut engine = library(&["switch"]).await;
    let config = Values::from([("chosen".into(), json!("case1"))]);
    let mut inputs = Values::from([("case1".into(), json!(20)), ("case2".into(), json!(30))]);
    assert_eq!(
        engine.execute("switch", &config, &inputs).unwrap()["selected"],
        20
    );
    inputs.insert("index".into(), json!(true));
    assert_eq!(
        engine.execute("switch", &config, &inputs).unwrap()["selected"],
        30
    );
}

#[tokio::test]
async fn switch_takes_true_false_and_whole_numbers_as_an_index() {
    let mut engine = library(&["switch"]).await;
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
            engine.execute("switch", &Values::new(), &inputs).unwrap()["selected"],
            value
        );
    }
}

#[tokio::test]
async fn hold_follows_while_it_is_open_and_keeps_the_last_value_while_closed() {
    let mut engine = Engine::new().unwrap();
    let source = "import hold from 'NODE'; export default { ...hold, inputs: { ...hold.inputs, value: input(number(), 0) } }";
    engine
        .register("hold", source.replace("NODE", &node_path("hold")))
        .await
        .unwrap();
    let hold = |value: i32, open: bool| {
        graph(json!({"h":{"kind":"hold","settings":{"value":value,"open":open}}}))
    };
    let mut live = engine.live(&hold(42, true)).unwrap();
    for (value, open, expected) in [(42, true, 42), (17, false, 42), (17, true, 17)] {
        live.update(&hold(value, open)).unwrap();
        live.step().unwrap();
        live.refresh(&["h".into()]).unwrap();
        assert!(live.errors().is_empty());
        assert_eq!(live.results()["h"]["value"], expected);
    }
}

#[tokio::test]
async fn a_gray_typed_into_a_color_keeps_its_hue() {
    let g = graph(json!({"on":{"kind":"color"}}));
    let mut hand = Hand::new(library(&["color"]).await, g);
    let hue = hand.setting("hue").clone();
    let field = hand.grips("edit")[0].0.clone();
    hand.act(&field, json!({"text":"#808080"}));
    assert_eq!(
        (hand.setting("hue"), hand.setting("saturation")),
        (&hue, &json!(0))
    );
}

#[tokio::test]
async fn a_color_pulled_out_of_an_input_begins_with_its_value() {
    let mut engine = library(&["color"]).await;
    for (color, opacity) in [
        (json!([0, 1, 0, 1]), json!(1)),
        (json!([0, 1, 0, 0.5]), json!(0.5)),
    ] {
        let g = graph(json!({"c":{"kind":"color","settings":{"color":color}}}));
        let result = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(result["c"]["color"], json!([0, 1, 0, opacity]));
    }
}

#[tokio::test]
async fn color_has_one_output_and_preserves_opacity_while_disabled() {
    let mut engine = library(&["color"]).await;
    let mut g = graph(json!({"c":{"kind":"color","settings":{"hue":480,"opacity":0.25}}}));
    for alpha in [false, true, false, true] {
        g.nodes[0].config.insert("alpha".into(), json!(alpha));
        let mut plan = engine.compile(&g).unwrap();
        let spec = &plan.interfaces()["c"];
        assert_eq!(spec.unused.contains("opacity"), !alpha);
        assert_eq!(spec.outputs.len(), 1);
        let opacity = if alpha { json!(0.25) } else { json!(1) };
        assert_eq!(plan.run().unwrap()["c"]["color"], json!([0, 1, 0, opacity]));
    }
}

#[tokio::test]
async fn a_cue_is_taken_once_and_never_replaced_by_a_list_edit() {
    let mut engine = Engine::new().unwrap();
    let source = "import cue from 'NODE'; export default { ...cue, inputs: { ...cue.inputs, names: input(array(string()), []), keys: input(array(string()), []), select: input(number(), 0) } }";
    engine
        .register("cue-list", source.replace("NODE", &node_path("cue-list")))
        .await
        .unwrap();
    let cues = |names: &[&str], select: i32, go: bool| {
        graph(
            json!({"stage":{"kind":"cue-list","settings":{"names":names,"keys":names,"select":select,"go":go}}}),
        )
    };
    let names = &["Lights", "Song", "Bow"];
    let mut live = engine.live(&cues(names, 0, false)).unwrap();
    let mut step = |names: &[&str], select, go, expected| {
        live.step().unwrap();
        live.update(&cues(names, select, go)).unwrap();
        live.refresh(&["stage".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let result = &live.results()["stage"];
        assert_eq!(
            json!([result["live"], result["next"], result["taken"]]),
            expected
        );
    };
    step(names, 0, false, json!([null, 0, false]));
    step(names, 2, true, json!([0, 2, true]));
    step(names, 2, false, json!([0, 2, false]));
    step(names, 2, true, json!([2, 2, true]));
    step(names, 2, true, json!([2, 2, false]));
    step(names, 0, false, json!([2, 0, false]));
    step(names, 0, true, json!([0, 1, true]));
    step(names, 0, true, json!([0, 1, false]));
    step(names, 2, false, json!([0, 2, false]));
    step(names, 0, true, json!([2, 0, true]));
    step(names, 0, false, json!([2, 0, false]));
    step(names, 0, true, json!([0, 1, true]));
    step(&["Song", "Lights"], 0, false, json!([1, 0, false]));
    step(&["Bow", "Lights"], 0, true, json!([1, null, false]));
    step(&[], 0, false, json!([null, null, false]));
    step(names, 0, true, json!([0, null, false]));
    step(names, 1, false, json!([0, 1, false]));
    for ready in [false, true] {
        let mut request = cues(names, 1, true);
        request.nodes[0].config.insert("ready".into(), json!(ready));
        live.update(&request).unwrap();
        live.step().unwrap();
        live.refresh(&["stage".into()]).unwrap();
        assert_eq!(live.results()["stage"]["live"], 0);
        assert_eq!(live.results()["stage"]["taken"], false);
    }
    let mut press = cues(names, 1, true);
    press.nodes[0].config.insert("pressed".into(), json!(true));
    live.update(&press).unwrap();
    live.step().unwrap();
    live.refresh(&["stage".into()]).unwrap();
    assert_eq!(live.results()["stage"]["live"], 1);
    assert_eq!(live.results()["stage"]["taken"], true);
    for (keys, labels, go) in [
        (["a", "b", "c"], ["A", "Flight", "A"], false),
        (["c", "a", "b"], ["A", "A", "Flight"], true),
    ] {
        let mut request = cues(&labels, 2, go);
        request.nodes[0].config.insert("keys".into(), json!(keys));
        live.update(&request).unwrap();
        live.step().unwrap();
        live.refresh(&["stage".into()]).unwrap();
    }
    assert_eq!(live.results()["stage"]["live"], 0);
    assert_eq!(live.results()["stage"]["taken"], true);
}
