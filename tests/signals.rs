use crate::common::{graph, library_node, refused, with_defaults};
use crate::fixture::Fixture;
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

#[test]
fn unwired_locals_are_checked_and_wired_null_is_never_a_fallback() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "gain",
            r#"export default class {
        factor = 2;
        mode = "x";
        static test = 'fields factor:number mode:{"type":"choice","union":[{"type":"literal","literal":"x"},{"type":"literal","literal":"y"}]}; in factor mode; out result:number';
        execute(rows) { return rows.map(({ factor }) => ({result: factor})); }
    }"#,
        )
        .unwrap();
    assert_eq!(engine.config("gain").unwrap()["factor"], 2);
    let config = Values::from([("factor".into(), json!(7))]);
    for (values, expected) in [
        (Values::new(), json!(7)),
        (Values::from([("factor".into(), json!(11))]), json!(11)),
        (Values::from([("factor".into(), Value::Null)]), Value::Null),
    ] {
        assert_eq!(
            engine.execute("gain", &config, &values).unwrap()["result"][0],
            expected
        );
    }
    assert_ne!(refused(&mut engine, "gain", &json!({"mode": "z"})), "");
    engine
        .fixture("empty", "export default class { static test = 'out value:number'; execute() { return [{ value: null }]; } }")
        .unwrap();
    let mut g = graph(json!({
        "a":{"kind":"empty"},
        "b":{"kind":"gain","values":{"factor":7},"inputs":{"factor":"a.value"}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["b".to_string()];
    let frame = look(&mut live, &ids, None);
    assert!(frame.displays["b"]["driven"]["factor"].is_null());
    live.refresh(&ids).unwrap();
    assert!(live.results()["b"]["result"][0].is_null());
    g.connections.clear();
    live.update(&g).unwrap();
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["b"]["result"][0], 7);
}

#[test]
fn local_union_accepts_more_than_the_type_of_its_default() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "selector",
            r#"export default class {
        index = 0;
        static test = 'fields index:number|boolean; in index; out value:number';
        execute(rows) { return rows.map(({ index }) => ({value: Number(index)})); }
    }"#,
        )
        .unwrap();
    let config = Values::from([("index".into(), json!(true))]);
    assert_eq!(
        engine.execute("selector", &config, &Values::new()).unwrap()["value"][0],
        1
    );
}

#[tokio::test]
async fn switch_keeps_its_socket_but_a_wired_index_counts_visible_positions() {
    let mut engine = library(&["switch"]).await;
    let config = Values::new();
    let mut inputs = Values::from([("case1".into(), json!(20)), ("case2".into(), json!(30))]);
    assert_eq!(
        engine.execute("switch", &config, &inputs).unwrap()["selected"][0],
        20
    );
    let config = Values::from([("chosen".into(), json!("case2"))]);
    inputs.insert("case3".into(), json!(40));
    assert_eq!(
        engine.execute("switch", &config, &inputs).unwrap()["selected"][0],
        30
    );
    inputs.insert("index".into(), json!(2));
    assert_eq!(
        engine.execute("switch", &config, &inputs).unwrap()["selected"][0],
        40
    );
}

#[tokio::test]
async fn choosing_a_case_saves_its_key_and_auto_clears_it() {
    let engine = library(&["switch"]).await;
    let mut switch = Hand::new(engine, graph(json!({"s":{"kind":"switch"}})));
    let press = json!({"gesture":"press","x":5,"y":5});
    let second = &switch.grips("press")[2].0;
    switch.act(second, press.clone());
    assert_eq!(switch.saved("chosen"), "case1");
    let auto = &switch.grips("press")[0].0;
    switch.act(auto, press);
    assert_eq!(switch.saved("chosen"), "");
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
            engine.execute("switch", &Values::new(), &inputs).unwrap()["selected"][0],
            value
        );
    }
}

#[test]
fn hold_follows_while_it_is_open_and_keeps_the_last_value_while_closed() {
    let mut engine = Engine::new().unwrap();
    with_defaults(&mut engine, "hold", json!({"value": 0}));
    let hold = |value: i32, open: bool| {
        graph(json!({"h":{"kind":"hold","values":{"value":value,"open":open}}}))
    };
    let mut live = engine.live(&hold(42, true)).unwrap();
    for (value, open, expected) in [(42, true, 42), (17, false, 42), (17, true, 17)] {
        live.update(&hold(value, open)).unwrap();
        live.step().unwrap();
        live.refresh(&["h".into()]).unwrap();
        assert!(live.errors().is_empty());
        assert_eq!(live.results()["h"]["value"][0], expected);
    }
}

#[tokio::test]
async fn a_gray_typed_into_a_color_keeps_its_hue() {
    let g = graph(json!({"on":{"kind":"color"}}));
    let mut hand = Hand::new(library(&["color"]).await, g);
    let hue = hand.saved("hue").clone();
    let field = hand.grips("edit")[0].0.clone();
    hand.act(&field, json!({"text":"#808080"}));
    assert_eq!(
        (hand.saved("hue"), hand.saved("saturation")),
        (&hue, &json!(0))
    );
}

#[tokio::test]
async fn a_color_pulled_out_of_an_input_begins_with_its_value() {
    let mut engine = library(&["color"]).await;
    for (color, opacity) in [
        (json!([0, 1, 0]), json!(1)),
        (json!([0, 1, 0, 1]), json!(1)),
        (json!([0, 1, 0, 0.5]), json!(0.5)),
    ] {
        let values = gemma::swatch(&color).unwrap();
        let g = graph(json!({"c":{"kind":"color","values":values}}));
        let result = engine.compile(&g).unwrap().run().unwrap();
        assert_eq!(result["c"]["color"][0], json!([0, 1, 0, opacity]));
    }
}

#[tokio::test]
async fn color_has_one_output_and_preserves_opacity_while_disabled() {
    let mut engine = library(&["color"]).await;
    let mut g = graph(json!({"c":{"kind":"color","values":{"hue":480,"opacity":0.25}}}));
    for alpha in [false, true, false, true] {
        g.nodes[0].config.insert("alpha".into(), json!(alpha));
        let mut plan = engine.compile(&g).unwrap();
        let spec = &plan.interfaces()["c"];
        assert!(spec.inputs.contains_key("opacity"));
        assert_eq!(spec.outputs.len(), 1);
        let opacity = if alpha { json!(0.25) } else { json!(1) };
        assert_eq!(
            plan.run().unwrap()["c"]["color"][0],
            json!([0, 1, 0, opacity])
        );
    }
}

#[test]
fn a_cue_is_taken_once_and_never_replaced_by_a_list_edit() {
    let mut engine = Engine::new().unwrap();
    with_defaults(
        &mut engine,
        "cue-list",
        json!({"names": [], "keys": [], "select": 0}),
    );
    let cues = |names: &[&str], select: i32, go: bool| {
        graph(
            json!({"stage":{"kind":"cue-list","values":{"names":names,"keys":names,"select":select,"go":go}}}),
        )
    };
    let names = &["Lights", "Song", "Bow"];
    let mut live = engine.live(&cues(names, 0, false)).unwrap();
    let mut step = |names: &[&str], select, go, expected| {
        live.step().unwrap();
        live.update(&cues(names, select, go)).unwrap();
        live.refresh(&["stage".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let result = crate::common::row(&live.results()["stage"]);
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
    step(names, 0, true, json!([0, 1, false]));
    step(names, 1, false, json!([0, 1, false]));
    for ready in [false, true] {
        let mut request = cues(names, 1, true);
        request.nodes[0].config.insert("ready".into(), json!(ready));
        live.update(&request).unwrap();
        live.step().unwrap();
        live.refresh(&["stage".into()]).unwrap();
        assert_eq!(live.results()["stage"]["live"][0], 0);
        assert_eq!(live.results()["stage"]["taken"][0], false);
    }
    let frame = look(&mut live, &["stage".into()], None);
    let button = crate::hand::controls(&frame.displays["stage"], "drag")[0].0;
    let press = json!({"gesture":"drag","begin":true,"x":5,"y":5,"dx":0,"dy":0});
    live.ui_action("stage", button, &press).unwrap();
    let tick = live.step().unwrap();
    live.refresh_at(
        &["stage".into()],
        std::time::Duration::from_secs_f64(tick.time),
    )
    .unwrap();
    assert_eq!(live.results()["stage"]["live"][0], 1);
    assert_eq!(live.results()["stage"]["taken"][0], true);
    for (keys, labels, go) in [
        (["a", "b", "c"], ["A", "Flight", "A"], false),
        (["c", "a", "b"], ["A", "A", "Flight"], true),
    ] {
        let mut request = cues(&labels, 2, go);
        request.nodes[0].config.insert("keys".into(), json!(keys));
        live.step().unwrap();
        live.update(&request).unwrap();
        live.refresh(&["stage".into()]).unwrap();
    }
    assert_eq!(live.results()["stage"]["live"][0], 0);
    assert_eq!(live.results()["stage"]["taken"][0], true);
}
