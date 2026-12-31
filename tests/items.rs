use crate::common::every_ms;
use crate::fixture::Fixture;
use gemma::{Engine, Presenter, Shape};
use serde_json::json;

#[test]
fn display_gets_the_last_result() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "face",
            "
        export default class {
            static test = 'fields x:number; in x; out y:number more*1:number[]';
            x = 3;
            calls = 0;
            execute({ x }) { this.calls++; return { y: x * 2, more: [[1], [this.calls]] }; }
            display({ x }, result) {
                return gp.text([this.calls, String(x), String(result?.y), JSON.stringify(result?.more)].join('/'));
            }
        }",
        )
        .unwrap();
    let mut graph = every_ms(json!({"face":{"kind":"face"}}));
    let mut live = engine.live(&graph).unwrap();
    let ids = ["face".into()];
    let mut presenter = Presenter::default();
    for (x, expected) in [(3, "1/3/6/[[1],[1]]"), (4, "2/4/8/[[1],[2]]")] {
        graph.nodes[0].config.insert("x".into(), json!(x));
        live.update(&graph).unwrap();
        live.refresh(&ids).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(live.results()["face"]["y"], x * 2);
        let show = live.prepare_preview(&ids, None, false);
        let card = &show(&mut presenter).unwrap().displays["face"];
        assert_eq!(card["card"]["root"]["text"], expected);
    }
}

#[test]
fn a_yes_or_no_counts_as_a_number_and_a_number_is_written_as_text() {
    let shape = |kind| serde_json::from_value::<Shape>(kind).unwrap();
    let [flag, number, text] =
        ["boolean", "number", "string"].map(|kind| shape(json!({"type": kind})));
    let either = shape(json!({"type": "union", "union": [{"type": "string"}, {"type": "number"}]}));
    assert!(number.rewrites(&flag) && text.rewrites(&number) && !either.rewrites(&number));
    let from = Shape::Union {
        union: vec![number.clone(), Shape::array(flag.clone(), None)],
    };
    let to = Shape::Union {
        union: vec![text.clone(), Shape::array(number.clone(), None)],
    };
    assert!(to.takes(&from));
    assert!(!text.takes(&flag) && !number.takes(&text) && !flag.takes(&number));
}

#[test]
fn a_setting_selects_the_input_type_and_whether_an_empty_input_can_run() {
    let mut engine = Engine::new().unwrap();
    engine.fixture("choose", r#"
        export default class {
            static test = 'vars M:{"type":"choice","union":[{"type":"literal","literal":"on"},{"type":"literal","literal":"off"}]}; fields mode:M; in x:{"type":"conditional","id":0,"extends":{"type":"literal","literal":"on"},"yes":{"type":"number"},"no":{"type":"undefined"}}; out ran:boolean';
            mode = "off";
            execute() { return { ran: true }; }
        }
    "#).unwrap();
    for (mode, kind) in [("off", Shape::Undefined), ("on", Shape::Number)] {
        let graph = every_ms(json!({"n":{"kind":"choose","values":{"mode":mode}}}));
        assert_eq!(engine.check(&graph).unwrap()["n"].inputs["x"], kind);
        let result = engine.compile(&graph).unwrap().run().unwrap();
        assert_eq!(
            result["n"].get("ran"),
            (mode == "off").then_some(&json!(true))
        );
    }
}

#[test]
fn memory_stays_until_the_type_of_a_variable_changes() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "first",
            "
        export default class {
            static test = 'fields x:unknown; in x:T; out value:T';
            x = 1;
            execute({ x }) { return { value: this.first ??= x }; }
        }",
        )
        .unwrap();
    let mut graph = every_ms(json!({"n":{"kind":"first"}}));
    let mut live = engine.live(&graph).unwrap();
    for (x, first) in [
        (json!(1), json!(1)),
        (json!(2), json!(1)),
        (json!("x"), json!("x")),
    ] {
        graph.nodes[0].config.insert("x".into(), x);
        live.update(&graph).unwrap();
        live.refresh(&["n".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(live.results()["n"]["value"], first);
    }
}

#[test]
fn a_write_survives_an_empty_result() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "send",
            "
        import { read, write } from '@gemma/core';
        export default class {
            static test = 'out heard:number|null';
            execute() {
                if (performance.now() === 0) { write('channel:Test', 17); return; }
                return { heard: read('channel:Test') };
            }
        }",
        )
        .unwrap();
    let graph = every_ms(json!({"n":{"kind":"send"}}));
    let mut live = engine.live(&graph).unwrap();
    for _ in 0..2 {
        live.step().unwrap();
        live.refresh(&["n".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
    }
    assert_eq!(live.results()["n"]["heard"], 17);
}
