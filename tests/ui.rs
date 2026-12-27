use crate::{common, hand::Hand, patience::until, shown::look};
use gemma::{Engine, Graph, Node, embedded_ui};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

fn editor() -> Engine {
    Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap()
}

fn figure(widget: &Value) -> [&str; 3] {
    let pane = widget.get("widget").unwrap_or(widget);
    let number = &pane["root"];
    let parts = [
        &number["text"],
        &number["children"][0]["text"],
        &number["edit"]["text"],
    ];
    parts.map(|text| text.as_str().unwrap_or_default())
}

fn single(kind: &str) -> Graph {
    serde_json::from_value(json!({"nodes":{"n":{"kind":kind}}})).unwrap()
}

fn arrived(
    live: &mut gemma::LiveGraph,
    presenter: &mut gemma::Presenter,
    ids: &[String],
) -> gemma::PreviewFrame {
    until(|| {
        let frame = live.prepare_frame(ids, None, false)(presenter).unwrap();
        if frame.late { Err("late") } else { Ok(frame) }
    })
}

#[tokio::test]
async fn nested_elements_share_the_validation_of_ports_and_actions() {
    let mut engine = editor();
    engine.register("bad",r#"
        export default { settings: { bad: setting(number({ unit: "%" }), 0), flag: setting(boolean(), true) },
          inputs: { a:number() }, outputs:{v:number()},
          execute:() => ({v:3}),
          display(context) {
            const field = gp.text("a");
            switch(context.config.bad) {
              case 1: return [ui.column([ui.ports(ui.field(field.ports({input:"a"})),{input:"a"})])];
              case 2: field.ports({output:"wrong"}); break;
              case 3: field.ports({input:"a",at:1.01}); break;
              case 4: field.ports({}); break;
              case 5: field.onPress(ui.action("unknown")); break;
              case 6: field.onPress(ui.flip("bad")); break;
              case 7: field.onDrag(ui.slide("bad",{min:3,max:3})); break;
              case 8: return [ui.fixed(0,12,field)];
              case 9: return [ui.readout({ input: "missing" })];
              case 10: field.onPress(ui.hold("flag")).onDrag(ui.slide("bad")); break;
              case 11: return [ui.field(gp.canvas(async () => {}))];
              case 12: return [ui.row([], {gap:-2})];
              case 13: return [ui.column([], {align:"between"})];
              case 14: return [ui.row([], {gpa:7})];
              case 15: return [ui.column([], {justify:"end"})];
              case 16: return [ui.number("bad", {min:3,max:2})];
              case 17: return [ui.readout({ output: "missing" })];
              case 18: field.onDrag(ui.flick("bad")); break;
              case 19: field.onPress(ui.flick("flag")); break;
              case 20: field.onDrag(ui.scrub("flag")); break;
              case 21: field.onDrag(ui.scrub("bad",{step:0})); break;
              case 22: gp.linear("red","green",Infinity); break;
              case 23: return [ui.row([], {gap:"tiny"})];
              case 24: return [ui.row("gone")];
              case 25: return [ui.select("bad", {options:["a"], action:"unknown"})];
              case 26: return [ui.select("bad")];
              case 27: return [ui.number("bad", {format:"gone"})];
              case 28: return [ui.number("bad", { format:"integer", step:0.5 })];
              case 29: field.onPress(ui.again()); break;
              case 30: field.edit("bad").onPress(ui.flip("flag")); break;
              case 31: field.edit("gone"); break;
              case 32: field.edit("flag"); break;
              case 33: field.edit("bad", {action:"unknown"}); break;
              case 34: field.edit("bad", {min:3,max:2}); break;
              case 35: field.onPress(ui.remove("a")); break;
              default: field.ports({input:"a",output:"v"}).onPress(ui.flip("flag"));
            }
            return [ui.field(gp.div().child(field))];
          }
        }"#).await.unwrap();
    let reasons = [
        "",
        "duplicate input anchor",
        "unknown output",
        "position",
        "input or output",
        "unknown action",
        "boolean setting",
        "range to slide",
        "Slot width",
        "unknown input",
        "press or a drag",
        "synchronous",
        "gap must be",
        "Invalid column align",
        "Unknown row option",
        "Unknown column option",
        "finite limits",
        "unknown output",
        "boolean setting",
        "gesture",
        "number setting",
        "positive step",
        "gradient angle",
        "gap must be",
        "array of widgets",
        "unknown action",
        "list of choices",
        "Unknown number format",
        "a whole step",
        "only an async execute",
        "a drag or typing",
        "unknown setting",
        "a number or a text",
        "unknown action",
        "finite limits",
        "not a row of a list",
    ];
    let nodes = (0..reasons.len())
        .map(|i| (format!("n{i}"), json!({"kind":"bad","settings":{"bad":i}})))
        .collect::<Value>();
    let graph = serde_json::from_value(json!({"nodes":nodes})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = live.interfaces().keys().cloned().collect::<Vec<_>>();
    let frame = look(&mut live, &ids, None);
    assert!(frame.errors.is_empty());
    for (i, reason) in reasons.into_iter().enumerate() {
        let d = &frame.displays[&format!("n{i}")];
        if i == 0 {
            assert!(d["error"].is_null(), "{d}");
        } else {
            assert!(
                d["error"].as_str().is_some_and(|s| s.contains(reason)),
                "{reason}: {d}"
            );
        }
    }
}

#[tokio::test]
async fn actions_propose_atomic_patches_and_cannot_overwrite_driven_settings() {
    let mut engine = editor();
    engine
        .register(
            "source",
            "export default {outputs:{out:number()},execute:()=>({out:0.75})}",
        )
        .await
        .unwrap();
    engine.register("pad",r#"
        export default { settings: { count: setting(number(), 0) },
          inputs: { level:input(number(),0.1), tint:input(vector(3),[0,0.2,0]) },
          actions:{
            move(event) {
              if(!Object.isFrozen(event) || !Object.isFrozen(event.config.tint)) throw Error("mutable input");
              return {level:event.x, tint:[event.x,event.y,1], count:event.config.count+1};
            },
            invalid:()=>({unknown:1}),
            async later(){return {count:5}},
          },
          display: () => [ui.field(gp.text("Move").onDrag(ui.action("move"))), ui.field(gp.text("Go").onPress(ui.action("move", {by:2})))]
        }"#).await.unwrap();
    let graph = serde_json::from_value(json!({"nodes":{
        "src":{"kind":"source"},
        "pad":{"kind":"pad","inputs":{"level":"src.out"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let event = json!({"x":0.4,"y":0.7,"gesture":"drag","fine":0.1});
    let patch = live.ui_action("pad", "move", &event).unwrap().values;
    assert_eq!(
        serde_json::to_value(&patch).unwrap(),
        json!({"tint":[0.4,0.7,1],"count":1})
    );
    assert_eq!(live.interfaces()["pad"].config["count"], 0);
    let widgets = &look(&mut live, &["pad".into()], None).displays["pad"]["widgets"];
    assert_eq!(
        widgets[0]["root"]["drag"],
        json!({"type":"action","name":"move"})
    );
    assert_eq!(
        widgets[1]["root"]["press"],
        json!({"type":"action","name":"move","data":{"by":2}})
    );
    for name in ["invalid", "missing", "later"] {
        assert!(live.ui_action("pad", name, &event).is_err());
    }
}

#[tokio::test]
async fn a_card_says_which_value_a_typed_text_stands_for() {
    let mut engine = editor();
    engine
        .register(
            "cells",
            r#"
        export default {
          settings: {
            title: setting(string(), "Old"),
            words: setting(array(string()), ["one","two"]),
            amounts: setting(array(number()), [1.5,0.25]),
            ink: setting(array(number()), [0,0,0]),
            tint: setting(any()),
            tints: setting(array(any()), []),
            turns: setting(number(), 2),
            size: setting(any()),
          },
          actions:{ fill:({path, text}) => ({ words:[text, typeof path[0], String(path[0] + 1)] }) },
          display:({config:{title, words, amounts}}) => [ui.field(gp.row().children([
            gp.text(title).edit("title"),
            ...words.map((word, i) => gp.text(word).edit("words", { path:[i], below:[i + 1], action:"fill" })),
            ...amounts.map((n, i) => gp.text(n).edit("amounts", { path:[i], format:"percentage", min:0, max:2 })),
            gp.text("Twice").edit("turns", { text:"2" }),
            gp.text("Black").edit("ink", { text:"000000" }),
            gp.text("Red").edit("turns", { text:"FF0000", action:"fill" }),
          ])), ui.number("size")],
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("cells")).unwrap();
    let display = &look(&mut live, &["n".into()], None).displays["n"];
    let cells = display["widgets"][0]["root"]["children"]
        .as_array()
        .unwrap();
    let rules = json!({"profile":"percentage","min":0,"max":2});
    assert_eq!(cells[0]["edit"], json!({"binding":"title","text":"Old"}));
    assert_eq!(
        cells[2]["edit"],
        json!({"binding":"words","path":"/1","below":"/2","action":"fill","text":"two"})
    );
    assert_eq!(
        cells[4]["edit"],
        json!({"binding":"amounts","path":"/1","rules":rules,"text":"25"})
    );
    assert_eq!(
        cells[5]["edit"],
        json!({"binding":"turns","rules":{},"text":"2"})
    );
    assert_eq!(cells[6]["edit"], json!({"binding":"ink","text":"000000"}));
    assert_eq!(
        cells[7]["edit"],
        json!({"binding":"turns","action":"fill","text":"FF0000"})
    );
    assert_eq!(
        display["widgets"][1]["root"]["edit"],
        json!({"binding":"size","path":"","rules":{},"text":""})
    );
    let mut act =
        |name: &str, event: Value| json!(live.ui_action("n", name, &event).unwrap().values);
    let typed = json!({"gesture":"type","begin":true,"binding":"title","path":"","rules":null,"text":"New"});
    assert_eq!(act("$gemma.edit", typed), json!({"title":"New"}));
    let typed = json!({"gesture":"type","begin":true,"binding":"amounts","path":"/1","rules":rules,"text":"300"});
    assert_eq!(act("$gemma.edit", typed), json!({"amounts":[1.5,2]}));
    let pasted = json!({"gesture":"paste","begin":true,"path":"/1","text":"a\tb\nc"});
    assert_eq!(
        act("fill", pasted),
        json!({"words":["a\tb\nc","number","2"]})
    );
    let typed = |binding: &str, path: &str, rules: Value, text: &str| json!({"gesture":"type","begin":true,"binding":binding,"path":path,"rules":rules,"text":text});
    for (path, rules, text, patch) in [
        ("tint", Value::Null, "", json!({})),
        ("tint", Value::Null, "#F00", json!({"tint":[1,0,0]})),
        (
            "tints/1",
            Value::Null,
            "#0F0",
            json!({"tints":[null,[0,1,0]]}),
        ),
        ("tints/0", Value::Null, "", json!({"tints":[null]})),
        ("size", json!({}), "", json!({})),
        ("size", json!({}), "2.5", json!({"size":2.5})),
    ] {
        let (binding, rest) = path.split_at(path.find('/').unwrap_or(path.len()));
        assert_eq!(act("$gemma.edit", typed(binding, rest, rules, text)), patch);
    }
    let pulled = |pixels: f64| json!({"gesture":"drag","begin":true,"binding":"size","path":"","rules":{},"room":100,"pixels":pixels});
    assert_eq!(act("$gemma.edit", pulled(0.)), json!({}));
    assert_eq!(act("$gemma.edit", pulled(4.)), json!({"size":0.2}));
    let refused = live.ui_action("n", "$gemma.edit", &typed("ink", "", Value::Null, ""));
    assert!(refused.unwrap_err().to_string().contains("Enter a color"));
}

#[tokio::test]
async fn a_field_shows_the_value_of_the_file_that_its_setting_refuses() {
    let mut engine = editor();
    let source = r#"
        export default {
          settings: {
            count: setting(number({ max: 9 }), 3),
            move: setting(vector(3), [1, 2, 3]),
            way: setting(choice("In turn", "Together"), "In turn"),
            word: setting(string(), "good", "", { check(word) { if (word === "bad") throw "Never say bad."; } }),
          },
          outputs: { sum: number() },
          execute: ({ config }) => ({ sum: config.count }),
          display: ({ config }) => [
            ui.number("count"), ui.row([0, 1, 2].map(i => ui.number("move", { path: [i] }))), ui.select("way"), ui.textLine("word"),
            ui.field(gp.text(config.word).edit("word")),
          ],
        }"#;
    engine.register("held", source).await.unwrap();
    let mut graph = single("held");
    let held =
        json!({"count": "seven", "move": [4, "x"], "way": "Back", "word": "bad", "none": null});
    graph.nodes[0].config = serde_json::from_value(held).unwrap();
    let mut live = engine.live(&graph).unwrap();
    assert_eq!(live.interfaces()["n"].config["count"], 3);
    let card = look(&mut live, &["n".into()], None).displays["n"]["widgets"].clone();
    let text = |part: &Value| json!([part["text"], part["edit"]["text"]]);
    let moved = |i: usize| text(&card[1]["children"][i]["root"]);
    assert_eq!(text(&card[0]["root"]), json!(["seven", "seven"]));
    let parts = [0, 1, 2].map(moved);
    assert_eq!(json!(parts), json!([["4", "4"], ["x", "x"], ["—", ""]]));
    assert!(card[2].to_string().contains("\"Back\""));
    assert_eq!(text(&card[3]["root"]), json!(["bad", "bad"]));
    assert_eq!(text(&card[4]["root"]), json!(["bad", "bad"]));
    let mut typed = |setting: &str, path: &str, rules: Value, text: &str| {
        let event = json!({"gesture":"type","begin":true,"binding":setting,"path":path,"rules":rules,"text":text});
        json!(live.ui_action("n", "$gemma.edit", &event).unwrap().values)
    };
    let first = typed("word", "", Value::Null, "good");
    assert_eq!(first, json!({"word": "good"}));
    assert_eq!(typed("word", "", Value::Null, "bad"), json!({}));
    let one = typed("move", "/1", json!({}), "9");
    assert_eq!(one, json!({"move": [4, 9, 3]}));
}

#[tokio::test]
async fn an_unset_address_can_be_picked_or_typed() {
    let mut engine = editor();
    engine
        .register(
            "reader",
            r#"export default { settings: { file: setting(address(".txt")) } }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("reader")).unwrap();
    assert_eq!(live.interfaces()["n"].config["file"], Value::Null);
    let card = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(card["error"].is_null(), "{card}");
    assert!(card.to_string().contains(r#""type":"file""#));
    let typed = json!({"gesture":"type","begin":true,"binding":"file","path":"","text":"a.txt"});
    let edit = live.ui_action("n", "$gemma.edit", &typed).unwrap();
    assert_eq!(edit.values["file"], "a.txt");
}

#[tokio::test]
async fn a_card_without_a_face_pulls_by_the_step_and_lists_what_an_address_names() {
    let mut engine = editor();
    engine
        .register(
            "plain",
            r#"
        export default {
          settings: {
            share: setting(number({ unit: "%", step: 0.1 }), 0.24),
            pause: setting(number({ unit: "s", step: 0.5 }), 1),
            hears: setting(address("midi:"), ""),
            plays: setting(address("midi:", { save: true }), ""),
            takes: setting(address(".json, image/*", { save: true }), ""),
          },
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("plain")).unwrap();
    let card = look(&mut live, &["n".into()], None).displays["n"].clone();
    let fields = &card["widgets"][0]["face"]["children"];
    let mut act = |i: usize, more: Value| {
        let edit = &fields[i]["children"][0]["edit"];
        let mut event =
            json!({"begin":true,"binding":edit["binding"],"path":"","rules":edit["rules"]});
        let event = event.as_object_mut().unwrap();
        event.extend(more.as_object().unwrap().clone());
        json!(
            live.ui_action("n", "$gemma.edit", &json!(event))
                .unwrap()
                .values
        )
    };
    for (i, pixels, text, pulled, typed) in [
        (0, 4., "33.3", json!({"share":0.4}), json!({"share":0.333})),
        (1, 3., "1.3 s", json!({"pause":2}), json!({"pause":1.3})),
    ] {
        let pull = json!({"gesture":"drag","room":100,"pixels":pixels});
        assert_eq!(act(i, pull), pulled);
        assert_eq!(act(i, json!({"gesture":"type","text":text})), typed);
    }
    let said = [2, 3, 4].map(|i| fields[i].to_string());
    assert!(said[0].contains(r#""of":"midiInput""#), "{}", said[0]);
    assert!(said[1].contains(r#""of":"midi""#), "{}", said[1]);
    assert!(said[2].contains(r#""endings":["json","#), "{}", said[2]);
}

#[tokio::test]
async fn replacing_the_toolkit_keeps_the_clock_plot_and_running_module() {
    let mut engine = editor();
    let toolkit = |heading: &str| {
        format!(
            "{}\nnumberProfiles.heading = {{ ...numberProfiles.default, format: n => ({{ text: '{heading} ' + n }}) }};",
            embedded_ui()
        )
    };
    engine
        .register(
            "clock",
            r#"
        let executions = 0;
        export default {
          outputs:{n:number(),seconds:number()},
          execute:()=>({n:++executions,seconds:performance.now() / 1000}),
          display: () => [ui.readout(5,{format:"heading"}),ui.readout({ output: "n" }),ui.readout({ output: "seconds" }, {label:"Time"})]
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("clock")).unwrap();
    let ids = ["n".into()];
    live.install_ui(&toolkit("Original")).unwrap();
    for t in [0, 25, 50] {
        live.advance_to(Duration::from_millis(t), 32).unwrap();
        look(&mut live, &ids, None);
    }
    let before = look(&mut live, &ids, None);
    let original = &before.displays["n"];
    assert_eq!(
        original["widgets"][0]["root"]["text"], "Original 5",
        "{original}"
    );
    assert_eq!(original["widgets"][2]["widget"]["root"]["text"], "0.05");
    live.install_ui(&toolkit("Updated")).unwrap();
    assert!(live.install_ui("let x = ;").is_err());
    let after = look(&mut live, &ids, None);
    let changed = &after.displays["n"];
    assert_eq!(changed["widgets"][0]["root"]["text"], "Updated 5");
    assert_eq!(original["widgets"][1], changed["widgets"][1]);
    live.advance_to(Duration::from_millis(75), 32).unwrap();
    let next = look(&mut live, &ids, None);
    assert_ne!(next.displays["n"]["widgets"][1], changed["widgets"][1]);
}

#[tokio::test]
async fn a_row_of_keys_is_built_once_while_the_rest_of_its_face_changes() {
    let mut engine = editor();
    let source = r#"export default {
        settings: { shape: setting(choice("Sine", "Square"), "Sine") }, outputs: {now: number()},
        execute: () => ({now: performance.now()}),
        display: ({outputs}) => [
            ui.select("shape"),
            ui.readout(outputs.now), ui.readout(outputs.now, {format: "built"}),
        ],
    }"#;
    engine.register("wave", source).await.unwrap();
    let mut live = engine.live(&single("wave")).unwrap();
    let count = "const build = keyboard;
        let built = 0;
        keyboard = (...given) => (built++, build(...given));
        numberProfiles.built = { ...numberProfiles.default, format: () => ({ text: String(built) }) };";
    live.install_ui(&(embedded_ui().to_owned() + count))
        .unwrap();
    let mut presenter = gemma::Presenter::default();
    let faces = [25, 50, 75].map(|t| {
        live.advance_to(Duration::from_millis(t), 32).unwrap();
        let face = live.prepare_preview(&["n".into()], None, false);
        face(&mut presenter).unwrap().displays["n"]["widgets"].clone()
    });
    assert_eq!(faces[2][1]["root"]["text"], "75");
    assert_eq!(faces[2][2]["root"]["text"], "1");
}

#[tokio::test]
async fn a_short_list_and_a_record_stay_the_same_objects_while_nothing_in_them_changes() {
    let mut engine = editor();
    let source = r#"import { number, struct, array } from "@gemma/core";
    import { memo } from "@gemma/core/internal.ts";
    let made = 0;
    const known = memo(() => ++made);
    export default {
        outputs: {now: number(), spot: struct({x: number()}), few: array(number())},
        execute: () => ({now: performance.now(), spot: {x: 1}, few: [1, 2]}),
        display: ({outputs}) => [
            ui.readout(outputs.now), ui.field(gp.text(known(outputs.spot) + " and " + known(outputs.few))),
        ],
    }"#;
    engine.register("still", source).await.unwrap();
    let mut live = engine.live(&single("still")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for t in [25, 50, 75] {
        live.advance_to(Duration::from_millis(t), 32).unwrap();
        let frame = arrived(&mut live, &mut presenter, &["n".into()]);
        let shown = common::face(&frame, "n").to_string();
        assert!(
            shown.contains("1 and 2") && shown.contains(&t.to_string()),
            "{shown}"
        );
    }
}

#[tokio::test]
async fn package_imports_in_validation_use_the_last_accepted_toolkit() {
    let source = r#"
        import { gp, ui } from "@gemma/core";
        export default {display: () => [ui.readout(5, {format: "tag"}), ui.field(gp.text("direct"))]};
    "#;
    let mut live = editor().live(&Graph::default()).unwrap();
    let tag =
        "numberProfiles.tag = { ...numberProfiles.default, format: () => ({ text: 'accepted' }) };";
    live.install_ui(&(embedded_ui().to_owned() + tag)).unwrap();
    live.register("tagged", source).await.unwrap();
    assert!(live.install_ui("numberProfiles.tag = ;").is_err());
    let mut validation = live.validation(None).unwrap();
    validation.register("tagged", source).await.unwrap();
    let (_, preview) = validation.template("tagged", &[]).unwrap();
    assert_eq!(
        preview["widgets"][0]["root"]["text"], "accepted",
        "{preview}"
    );
    assert_eq!(preview["widgets"][1]["root"]["text"], "direct");
    assert_eq!(preview, live.template("tagged", &[]).unwrap().1);
}

#[tokio::test]
async fn automatic_anchors_respect_explicit_placement() {
    let mut engine = editor();
    engine
        .register(
            "panel",
            r#"
        export default {
          inputs: { level:input(number(),0), tint:input(vector(3),[0,0,0]), term:() => input(optional(number()), null) },
          outputs:{level:number(), signal:number()},
          display: () => [
            ui.fixed(200,120,gp.div().children([
              gp.text("Level").onDrag(ui.slide("level")),
              gp.text("Tint").ports({input:"tint"}),
            ])),
            ui.readout({ output: "signal" }),
            ui.readout({ output: "level" }),
            ui.ports(ui.field(gp.text("Out")),{output:"level"}),
            ui.readout({ input: "term1" }),
          ],
        }
    "#,
        )
        .await
        .unwrap();
    let mut graph = single("panel");
    graph.nodes[0].open = ["term0", "term1", "term2"].map(String::from).into();
    let mut live = engine.live(&graph).unwrap();
    let d = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(d["error"].is_null(), "{d}");
    let widgets = d["widgets"].as_array().unwrap();
    let nodes = &widgets[0]["root"]["children"];
    assert_eq!(nodes[0]["anchors"], json!([{"input":"level"}]));
    assert_eq!(nodes[1]["anchors"], json!([{"input":"tint"}]));
    assert_eq!(widgets[1]["ends"][0]["output"], "signal");
    assert_eq!(widgets[2]["type"], "surface");
    assert_eq!(widgets[3]["ends"][0]["output"], "level");
    assert_eq!(widgets[4]["ends"][0]["input"], "term1");
    let rows = widgets[5]["children"].as_array().unwrap().iter();
    let rows = rows.map(|row| row["ends"][0]["input"].as_str().unwrap());
    assert!(rows.eq(["term0", "term2", "term"]));
    assert_eq!(widgets.len(), 6);
}

#[tokio::test]
async fn toolkit_diagnostics_name_the_edited_file_and_prior_builders_still_work() {
    let mut engine = editor();
    engine
        .register(
            "custom",
            r#"
        const title = gp.text("Title");
        export default {display:()=>[ui.field(gp.row().child(title)), ui.readout(5, {format: "extra"})]};
    "#,
        )
        .await
        .unwrap();
    let wrong = "export default { settings: { n: setting(number(), 0) }, display: () => [ui.number('n', { min: 3, max: 2 })] };";
    engine.register("wrong", wrong).await.unwrap();
    let mut live = engine.live(&single("wrong")).unwrap();
    let error = &look(&mut live, &["n".into()], None).displays["n"]["error"];
    let mut lines = include_str!("../ui/layout.ts").lines();
    let line = lines
        .position(|line| line.contains("Expected finite limits and a positive step"))
        .unwrap()
        + 1;
    let place = format!("ui/layout.ts:{line}:");
    assert!(error.as_str().unwrap().contains(&place), "{error}");
    live.update(&single("custom")).unwrap();
    let script = |s: &str| {
        format!(
            "{}// @gemma-ui extra.ts\nnumberProfiles.extra = {s}",
            embedded_ui()
        )
    };
    let broken = live.install_ui(&script(";")).unwrap_err().to_string();
    assert!(broken.contains("ui/extra.ts"), "{broken}");
    live.install_ui(&script(
        "{ ...numberProfiles.default, format() {\n  throw Error('missing color');\n} };",
    ))
    .unwrap();
    let error = &look(&mut live, &["n".into()], None).displays["n"]["error"];
    assert!(
        error.as_str().unwrap().contains("ui/extra.ts:2:"),
        "{error}"
    );
    live.install_ui(&script(
        "{ ...numberProfiles.default, format: () => ({ text: 'Updated' }) };",
    ))
    .unwrap();
    let result = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(result["error"].is_null(), "{result}");
    assert_eq!(result["widgets"][0]["root"]["children"][0]["text"], "Title");
    assert_eq!(result["widgets"][1]["root"]["text"], "Updated");
}

#[tokio::test]
async fn isolated_previews_read_committed_values_without_reexecuting_or_sharing_module_state() {
    let mut engine = editor();
    engine.register("watch", r#"
        let calls = 0;
        export default {
            outputs:{now:number(),label:string()},
            execute() { calls++; return {now:performance.now(), label:"\0hello"}; },
            display({outputs}) {
                if (calls || outputs.label !== "\0hello") throw Error("shared runtime or corrupt string");
                return [ui.readout({ output: "now" }, {label:"Time"})];
            }
        }
    "#).await.unwrap();
    let mut live = engine.live(&single("watch")).unwrap();
    let ids = ["n".into()];
    live.advance_to(Duration::from_millis(25), 32).unwrap();
    let first = live.prepare_preview(&ids, None, false);
    live.advance_to(Duration::from_millis(50), 32).unwrap();
    let mut renderer = gemma::Presenter::default();
    let shown = |seen: gemma::DisplayFrame| {
        seen.displays["n"]["widgets"][0]["widget"]["root"]["text"].clone()
    };
    assert_eq!(shown(first(&mut renderer).unwrap()), "25");
    live.install_ui(embedded_ui()).unwrap();
    let new = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(shown(new), "50");
    let mut graph = single("watch");
    graph.ticks = 100;
    live.update(&graph).unwrap();
    live.advance_to(Duration::from_millis(10), 2).unwrap();
    let retimed = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(shown(retimed), "10");
    live.reset().unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let reset = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(shown(reset), "0");
}

#[tokio::test]
async fn isolated_previews_preserve_media() {
    let mut engine = editor();
    engine
        .register(
            "media",
            r#"
        export default {
            outputs:{image:texture(), points:mesh({position:vector(3)})},
            execute() {
                const image = { width:1,height:1, data: new Uint8Array([255,0,0,255]) };
                return {image, points:{position:[1,2,3,4,5,6,7,8,9]}};
            },
            display({outputs}) {
                if (glance(outputs.image).data[3] !== 255 ||
                    outputs.points.position[2] !== 3)
                    throw Error("invalid data");
                return [ui.readout({ output: "image" },{label:"Image"})];
            }
        }
    "#,
        )
        .await
        .unwrap();
    let listed = "export default {
        outputs: { image: texture() },
        execute: () => ({ image: { width: 1, height: 1, data: new Uint8Array([255, 0, 0, 255]) } }),
        display: () => [ui.readout({ output: 'image' })],
    }";
    engine.register("listed", listed).await.unwrap();
    let graph = json!({"nodes":{"n":{"kind":"media"},"listed":{"kind":"listed"}}});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let ids = ["n".into(), "listed".into()];
    let preview =
        live.prepare_preview(&ids, None, false)(&mut gemma::Presenter::default()).unwrap();
    for id in &ids {
        let display = &preview.displays[id];
        assert_eq!(display["error"], Value::Null);
        let shown = &display["widgets"][0]["widget"]["root"];
        assert!(shown["children"][0]["image"].is_object(), "{shown}");
    }
}

#[tokio::test]
async fn large_media_reach_a_card_bit_for_bit_also_after_a_crash() {
    let mut engine = editor();
    let source = r#"
        const size = { width: 511, height: 257 }, area = size.width * size.height, plain = { position: vector(3) };
        const bytes = (n, seed) => Uint8Array.from({ length: n }, (_, i) => i * 167 + (i >> 8) * 13 + seed);
        const odd = [-0, 1e-45, 3.4028234e38, -1e-38, 0.1];
        const floats = (n, seed) => Float32Array.from({ length: n }, (_, i) => i % 7 ? i / 7 + seed : odd[i / 7 % 5]);
        const solid = { position: vector(3), shade: number() };
        const outputs = {
            color: texture(), gray: texture(), depth: texture(),
            solid: mesh(solid), none: mesh(plain),
        };
        const make = seed => ({
            color: { ...size, data: bytes(4 * area, seed).map((n, i) => i % 4 === 3 ? n | 1 : n) },
            gray: { ...size, data: bytes(area, seed + 1) },
            depth: { ...size, data: floats(area, seed) },
            solid: { position: floats(90000, seed), shade: floats(30000, seed + 1) },
            none: { position: [] },
        });
        const digest = (read, look = (value, key) => key ? value[key] : value.data) => [["color"], ["gray"], ["depth"], ["solid", "position"], ["solid", "shade"], ["none", "position"]]
            .map(([port, attribute]) => Bun.hash(look(read(port), attribute))).join();
        export default {
            settings: { seed: setting(number(), 0), stop: setting(string(), "") }, outputs: { ...outputs, digest: string() },
            EXECUTE({ seed, stop }) {
                if (stop === "simulation") process.exit(1);
                const media = make(seed);
                return { ...media, digest: digest(port => media[port]) };
            },
            display({ config, outputs }) {
                if (config.stop === "display") process.exit(1);
                return [ui.field(gp.text(outputs.digest === digest(port => outputs[port], (media, attribute) => attribute ? media[attribute] : glance(media).data) ? "Same " + config.seed : "Different"))];
            },
        }"#;
    for (kind, execute) in [("direct", "execute"), ("threaded", "async execute")] {
        let source = source.replace("EXECUTE", execute);
        engine.register(kind, source).await.unwrap();
    }
    let graph = |seed: u32, stop: &str| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "a":{"kind":"direct","settings":{"seed":seed,"stop":stop}},
            "b":{"kind":"threaded","settings":{"seed":seed + 50}}
        }}))
        .unwrap()
    };
    let ids = ["a".to_owned(), "b".to_owned()];
    let mut live = engine.live(&graph(0, "")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for (seed, stop) in [(1, ""), (2, "display"), (2, ""), (3, "simulation"), (4, "")] {
        live.update(&graph(seed, stop)).unwrap();
        let stepped = live.step();
        assert_eq!(stepped.is_err(), stop == "simulation", "{seed}");
        if stepped.is_err() {
            continue;
        }
        assert!(live.settle(Duration::from_secs(30)).unwrap());
        live.step().unwrap();
        if stop == "display" {
            let frame = live.prepare_frame(&ids, None, false)(&mut presenter);
            assert!(frame.is_err());
            continue;
        }
        let frame = arrived(&mut live, &mut presenter, &ids);
        assert!(frame.errors.is_empty(), "{seed}: {:?}", frame.errors);
        for (id, seed) in [("a", seed), ("b", seed + 50)] {
            let shown = common::face(&frame, id).to_string();
            assert!(
                shown.contains(&format!("\"Same {seed}\"")),
                "{id} at {seed}: {shown}"
            );
        }
    }
}

#[tokio::test]
async fn waiting_pictures_in_a_list_keep_their_samples_apart() {
    let mut engine = editor();
    let source = r#"export default {
        settings: { seed: setting(number(), 0) }, outputs: { list: array(texture(), 3) },
        execute: ({ seed }) => ({ list: [0, 1, 2].map(i => ({ width: 1, height: 1, data: () => {
            if (i === 1) throw Error("torn");
            return new Uint8Array([seed, i, 7, 255]);
        } })) }),
    }"#;
    engine.register("source", source).await.unwrap();
    for (kind, read) in [
        ("reads", "glance(image).data.join()"),
        ("sizes", "image.width"),
    ] {
        let card = format!(
            r#"export default {{
                inputs: {{ list: array(texture(), 3) }},
                display({{ ports }}) {{
                    const look = image => {{
                        try {{ return {read}; }}
                        catch (error) {{ return String(error).includes("torn") ? "torn" : "?"; }}
                    }};
                    return [ui.field(gp.text((ports.list.value ?? []).map(look).join(" | ")))];
                }},
            }}"#
        );
        engine.register(kind, card).await.unwrap();
    }
    let graph = |seed: u32| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "s":{"kind":"source","settings":{"seed":seed}},
            "a":{"kind":"sizes","inputs":{"list":"s.list"}},
            "b":{"kind":"reads","inputs":{"list":"s.list"}},
            "c":{"kind":"sizes","inputs":{"list":"s.list"}}
        }}))
        .unwrap()
    };
    let mut live = engine.live(&graph(1)).unwrap();
    let mut presenter = gemma::Presenter::default();
    for (seed, visible) in [
        (1, "ac"),
        (1, "abc"),
        (2, "abc"),
        (3, "b"),
        (3, "cba"),
        (4, "ca"),
        (4, "b"),
    ] {
        live.update(&graph(seed)).unwrap();
        live.step().unwrap();
        let ids: Vec<_> = visible.chars().map(String::from).collect();
        let frame = arrived(&mut live, &mut presenter, &ids);
        for id in &ids {
            let shown = common::face(&frame, id).to_string();
            let expected = if id == "b" {
                format!("{seed},0,7,255 | torn | {seed},2,7,255")
            } else {
                "1 | 1 | 1".into()
            };
            assert!(shown.contains(&expected), "{id} at {seed}: {shown}");
        }
    }
}

#[tokio::test]
async fn a_node_reads_what_comes_in_by_its_fields() {
    let mut engine = editor();
    let source = r#"export default {
        outputs: { image: texture(), mesh: mesh({ position: vector(3) }), places: array(struct({ position: vector(3), name: optional(string()) })) },
        execute: () => ({
            image: { width: 2, height: 1, label: "image", data: () => Buffer.from([1, 2, 3, 4, 5, 6, 7, 8]) },
            mesh: { position: [0, 0, 0, 1, 0, 0, 0, 1, 0], label: "mesh" },
            places: { length: 2, position: [0, 0, 0, 5, 0, 0], name: ["a", null], label: { text: "places" } },
        }),
    }"#;
    let reader = r#"export default {
        inputs: { image: texture(), mesh: mesh({ position: vector(3) }), places: points({ position: vector(3), name: optional(string()) }) },
        outputs: { read: any() },
        execute({ image, mesh, places }) {
            const lists = { image: image.data, mesh: mesh.position, places: places.position }, once = image.data === lists.image;
            const read = [...Object.values(lists), places.name].map(list => [list.constructor.name, ...list]);
            return { read: [image.width, image.height, places.length, once, "data" in { ...image }, ...read] };
        },
        display({ ports }) {
            let said = "";
            try { said += ports.image.value.data; } catch (error) { said = error.message; }
            said += [ports.image.value.label, ports.mesh.value.label, ports.places.value.label.text].join("-");
            return [ui.field(gp.text(said))];
        },
    }"#;
    for (kind, code) in [("source", source), ("reader", reader)] {
        engine.register(kind, code).await.unwrap();
    }
    let ids = ["s", "a", "b"].map(String::from);
    let mut nodes = json!({"s": {"kind": "source"}});
    for id in &ids[1..] {
        let inputs = json!({"image": "s.image", "mesh": "s.mesh", "places": "s.places"});
        nodes[id] = json!({"kind": "reader", "inputs": inputs});
    }
    let mut live = engine.live(&common::wired(nodes, [])).unwrap();
    live.step().unwrap();
    live.refresh(&ids).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    let frame = arrived(&mut live, &mut gemma::Presenter::default(), &ids);
    for id in ["a", "b"] {
        assert_eq!(
            live.results()[id]["read"],
            json!([
                2,
                1,
                2,
                true,
                false,
                ["Uint8Array", 1, 2, 3, 4, 5, 6, 7, 8],
                ["Float32Array", 0, 0, 0, 1, 0, 0, 0, 1, 0],
                ["Float64Array", 0, 0, 0, 5, 0, 0],
                ["Array", "a", null]
            ])
        );
        let shown = common::face(&frame, id).to_string();
        assert!(
            shown.contains("a small version of a texture from glance(texture)")
                && shown.contains("image-mesh-places"),
            "{shown}"
        );
    }
}

#[tokio::test]
async fn a_picture_on_a_card_keeps_its_pixels_or_takes_their_mean_and_numbers_get_colors() {
    let source = r#"const color = [10,20,30,255, 200,100,50,128, 9,9,9,0, 0,0,0,255], gray = [0,7,128,255];
    const fourTimes = (pixels, wide) => [0, 1, 0, 1].flatMap(row => [0, 1, 0, 1].flatMap(column => pixels.slice(wide * (2 * row + column)).slice(0, wide)));
    export default {
        settings: { read: setting(boolean(), false) }, outputs: Object.fromEntries(["color", "colors", "gray", "grays", "number", "vector"].map(name => [name, texture()])),
        execute: () => ({
            color: { width: 2, height: 2, data: new Uint8Array(color) },
            colors: { width: 4, height: 4, data: new Uint8Array(fourTimes(color, 4)) },
            gray: { width: 2, height: 2, data: new Uint8Array(gray) },
            grays: { width: 4, height: 4, data: new Uint8Array(fourTimes(gray, 1)) },
            number: { width: 2, height: 1, data: new Float32Array([-1, 0.5]) },
            vector: { width: 2, height: 1, data: new Float32Array([0, 0, -3, 0]) },
        }),
        display({ config, outputs }) {
            const images = Object.values(outputs).map(picture => gp.image({ ...picture }, { width: 1, height: 1 }));
            const literal = config.read && glance(outputs.color).data.join() + " " + glance({ ...outputs.gray }).data.join() + " " + glance({ width: 1, height: 1, data: Float32Array.of(-3) }).data.join();
            return [ui.field(gp.div().children([...images, gp.text(literal)]))];
        },
    }"#;
    let mut presenter = gemma::Presenter::default();
    for read in [false, true] {
        let mut engine = editor();
        engine.register("print", source).await.unwrap();
        let mut graph = single("print");
        graph.nodes[0].config.insert("read".into(), json!(read));
        let mut live = engine.live(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let frame = arrived(&mut live, &mut presenter, &["n".into()]);
        let shown = common::face(&frame, "n");
        assert_eq!(shown["error"], Value::Null, "{shown}");
        let literal = "10,20,30,255,200,100,50,128,0,0,0,0,0,0,0,255 0,7,128,255 -3";
        assert_eq!(shown.to_string().contains(literal), read, "{shown}");
        let children = &shown["widgets"][0]["root"]["children"];
        let images = children.as_array().unwrap().iter().filter_map(|child| {
            let part = &frame.parts[&(child["image"].as_u64()? as u32)];
            let image: Value = serde_json::from_str(part.get()).unwrap();
            let bytes = &frame.prints[&(image["pixels"].as_u64()? as u32)];
            Some((
                image["columns"].clone(),
                image["rows"].clone(),
                bytes.to_vec(),
            ))
        });
        let expected = [
            (
                2,
                2,
                vec![30, 20, 10, 255, 50, 100, 200, 128, 0, 0, 0, 0, 0, 0, 0, 255],
            ),
            (2, 2, [28, 47, 96, 160].repeat(4)),
            (
                2,
                2,
                vec![
                    0, 0, 0, 255, 46, 46, 46, 255, 188, 188, 188, 255, 255, 255, 255, 255,
                ],
            ),
            (2, 2, [166, 166, 166, 255].repeat(4)),
            (2, 1, vec![255, 137, 63, 255, 188, 188, 188, 255]),
            (2, 1, vec![0, 0, 0, 255, 157, 157, 0, 255]),
        ];
        let expected = expected.map(|(columns, rows, bytes)| (json!(columns), json!(rows), bytes));
        assert_eq!(images.collect::<Vec<_>>(), expected);
    }
}

#[tokio::test]
async fn a_card_keeps_the_error_until_the_picture_is_replaced() {
    let mut engine = editor();
    let source = r#"let tries = 0;
        export default {
            outputs: { image: texture() },
            execute: () => ({ image: { width: 1, height: 1, data: () => {
                if (!tries++) throw Error("out of ink");
                return new Uint8Array([1, 2, 3, 255]);
            } } }),
            display: ({ outputs }) => [ui.field(gp.text(instruments.faultOf(outputs.image) ?? glance(outputs.image).data.join()))],
        }"#;
    engine.register("ink", source).await.unwrap();
    let mut live = engine.live(&single("ink")).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut card = |live: &mut gemma::LiveGraph| {
        let frame = arrived(live, &mut presenter, &["n".into()]);
        common::face(&frame, "n").to_string()
    };
    assert!(card(&mut live).contains("out of ink"));
    live.refresh(&["n".into()]).unwrap();
    assert!(live.read_buffer("n", "image", None).is_err());
    assert!(card(&mut live).contains("out of ink"));
}

#[tokio::test]
async fn a_face_that_read_something_gets_it_at_once_from_then_on() {
    let mesh = "mesh({ x: number() })";
    let picture = "{ width: 1, height: 1, data: new Uint8Array([n, 0, 0, 255]) }";
    for (port, given, read) in [
        ("texture()", picture, "glance(outputs.port)?.data[0]"),
        (
            mesh,
            "{ position: Array(9).fill(0), x: [n, n, n] }",
            "outputs.port.x[0]",
        ),
    ] {
        let mut engine = editor();
        let source = format!(
            "let runs = 0;
            export default {{
                settings: {{ n: setting(number(), 0) }}, outputs: {{ port: {port} }},
                execute: ({{ n }}) => ({{ port: {given} }}),
                display({{ outputs }}) {{ runs++; return [ui.field(gp.text({read} + ' in run ' + runs))]; }},
            }}"
        );
        engine.register("n", source).await.unwrap();
        let graph = |n: u32| -> Graph {
            serde_json::from_value(json!({"nodes":{"n":{"kind":"n","settings":{"n":n}}}})).unwrap()
        };
        let mut live = engine.live(&graph(0)).unwrap();
        let mut presenter = gemma::Presenter::default();
        for (n, run) in [(1, 2), (2, 3), (3, 4)] {
            live.update(&graph(n)).unwrap();
            live.step().unwrap();
            let frame = arrived(&mut live, &mut presenter, &["n".into()]);
            let shown = common::face(&frame, "n").to_string();
            assert!(shown.contains(&format!("\"{n} in run {run}\"")), "{shown}");
        }
    }
}

#[tokio::test]
async fn a_mesh_that_no_face_reads_is_not_worked_out() {
    let mut engine = editor();
    let source = "export default {
        outputs: { mesh: mesh({ x: number() }) },
        execute: () => ({ mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, () => { throw Error('worked out'); }, 7) }),
        display: ({ outputs }) => [ui.field(gp.text(Object.keys(outputs.mesh).includes('x') ? 'unread' : 'missing' ))],
    }";
    engine.register("n", source).await.unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    live.step().unwrap();
    let mut presenter = gemma::Presenter::default();
    let frame = arrived(&mut live, &mut presenter, &["n".into()]);
    let shown = common::face(&frame, "n").to_string();
    assert!(
        shown.contains("unread") && frame.errors.is_empty(),
        "{shown}"
    );
}

#[tokio::test]
async fn a_failed_thumbnail_stays_on_the_face_and_leaves_the_mesh_unread() {
    let mut engine = editor();
    let source = r#"
        import { canvas, plate, readout } from "@gemma/ui";
        const { lateMesh } = globalThis[Symbol.for("gemma.media")], columns = { position: vector(3) };
        export default {
            outputs: { shape: mesh(columns), n: number() },
            execute() {
                const shape = lateMesh(columns, () => { throw "Read triangles"; }, 3, {
                    preview() { throw "Picture broke"; },
                });
                return { shape, n: 7, still: () => { throw "Still broke"; } };
            },
            display(_, { shape, error, still }) {
                return plate(canvas(200, 80, p => p.show(shape, 0, 0, 200, 80)), readout(error));
            },
        }"#;
    engine.register("n", source).await.unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    let ids = ["n".into()];
    let mut presenter = gemma::Presenter::default();
    for _ in 0..2 {
        live.refresh(&ids).unwrap();
        let frame = arrived(&mut live, &mut presenter, &ids);
        let mut card = common::face(&frame, "n");
        complete(&mut card, &frame);
        let text = card.to_string();
        assert!(
            text.contains("Picture broke") && text.contains("Still broke"),
            "{text}"
        );
        assert!(card["error"].is_null() && card["media_error"].is_null());
        assert!(frame.errors.is_empty() && live.errors().is_empty());
        assert_eq!(live.results()["n"]["n"], 7);
    }
}

#[tokio::test]
async fn a_face_takes_places_that_are_still_on_the_graphics_card() {
    if !common::graphics() {
        return;
    }
    let mut engine = editor();
    let source = "
        import { computeColumns } from 'ROOT/libraries/graphics/pass.ts';
        import { withoutGaps } from 'ROOT/libraries/scene/places.ts';
        const kinds = { position: vector(3) }, code = `@group(0) @binding(1) var<storage, read_write> position: array<f32>;
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { position[id.x] = 1; }`;
        export default {
            outputs: { places: points(kinds) },
            execute: () => ({ places: { length: 3, ...computeColumns({ code, groups: 1, columns: { position: 9 } }) } }),
            display: ({ outputs }) => [ui.field(gp.text(withoutGaps(outputs.places).length + ' places'))],
        };";
    let source = source.replace("ROOT", env!("CARGO_MANIFEST_DIR"));
    engine.register("n", source).await.unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    live.step().unwrap();
    let mut presenter = gemma::Presenter::default();
    let frame = arrived(&mut live, &mut presenter, &["n".into()]);
    let shown = common::face(&frame, "n").to_string();
    assert!(
        shown.contains("3 places") && frame.errors.is_empty(),
        "{shown}"
    );
}

#[tokio::test]
async fn a_list_that_stays_is_searched_for_waiting_pictures_only_once() {
    let mut engine = editor();
    for (kind, source) in [
        (
            "list",
            r#"globalThis.tries = 0;
            const make = draw => ({ width: 1, height: 1, data: draw });
            export default {
                outputs: { list: array(texture()) },
                execute: () => ({ list: [make(() => new Uint8Array([1, 2, 3, 4])), make(() => { tries++; throw Error("torn"); })] }),
            }"#,
        ),
        (
            "card",
            r#"export default {
                settings: { at: setting(number(), 0) },
                inputs: { list: array(texture()), n: input(number(), 0) }, outputs: { tries: number() },
                execute: () => (performance.now(), ({ tries })),
                display: ({ config, ports }) => [ui.field(gp.text(glance(ports.list.value[config.at]).data.join()))],
            }"#,
        ),
        (
            "number",
            "export default { settings: { value: setting(number(), 0) }, outputs: { value: number() }, execute: ({ value }) => ({ value: value }) }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = |value: i32| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "list":{"kind":"list"},
            "good":{"kind":"card","inputs":{"list":"list.list"}},
            "torn":{"kind":"card","inputs":{"n":"number.value","list":"list.list"},"settings":{"at":1}},
            "number":{"kind":"number","settings":{"value":value}}
        }}))
        .unwrap()
    };
    let mut live = engine.live(&graph(0)).unwrap();
    let mut presenter = gemma::Presenter::default();
    let ids = ["good", "torn"].map(String::from);
    let mut tries = |live: &mut gemma::LiveGraph, value| {
        live.update(&graph(value)).unwrap();
        live.step().unwrap();
        for layout in [true, false] {
            let shown = live.prepare_preview(&ids, None, layout)(&mut presenter).unwrap();
            assert!(shown.displays["good"].to_string().contains("1,2,3,4"));
            assert!(shown.displays["torn"]["error"].to_string().contains("torn"));
        }
        live.refresh(&ids).unwrap();
        live.results()["good"]["tries"].as_f64().unwrap()
    };
    let first = tries(&mut live, 1);
    assert!(first > 0.);
    assert_eq!(tries(&mut live, 2), first);
    assert_eq!(tries(&mut live, 3), first);
}

#[tokio::test]
async fn a_picture_that_never_gets_done_switches_off_its_node_and_no_other() {
    let mut scripts = gemma::Scripts::embedded();
    scripts
        .engine
        .get_mut("bun")
        .unwrap()
        .push_str("\nglobalThis.limitPictures = () => { watch.budget = 100; };");
    let mut engine = Engine::in_project_with_scripts(
        ".".as_ref(),
        gemma::embedded_prelude(),
        None,
        embedded_ui(),
        scripts.into(),
        None,
    )
    .unwrap();
    let ink = r#"export default {
        settings: { slow: setting(boolean(), true) }, outputs: { image: texture() },
        execute({ slow }) {
            const tick = Math.round(performance.now());
            return { image: { width: 1, height: 1, data: () => {
                while (slow) Bun.sleepSync(1);
                return new Uint8Array([tick, 2, 3, 4]);
            } } };
        },
    }"#;
    let view = r#"export default {
        inputs: { image: texture() },
        display: ({ ports }) => [ui.field(gp.text(ports.image.value ? glance(ports.image.value).data.join() : "none"))],
    }"#;
    let sum = r#"export default {
        inputs: { image: texture() }, outputs: { sum: number() },
        execute: ({ image }) => ({ sum: image && image.data.reduce((sum, n) => sum + n) }),
    }"#;
    let kinds = [("ink", ink), ("view", view), ("sum", sum)];
    for (kind, source) in kinds {
        engine.register(kind, source).await.unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({
        "ticks":1000,
        "nodes":{
            "ink":{"kind":"ink"},
            "fine":{"kind":"ink","settings":{"slow":false}},
            "dark":{"kind":"view","inputs":{"image":"ink.image"}},
            "lit":{"kind":"view","inputs":{"image":"fine.image"}},
            "sum":{"kind":"sum"}
        }
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let cards = ["dark", "lit"].map(String::from);
    let mut presenter = gemma::Presenter::default();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let first = live.prepare_preview(&cards[1..], None, false)(&mut presenter).unwrap();
    assert!(first.displays["lit"].to_string().contains("0,2,3,4"));

    let sketch = r#"globalThis.limitPictures();
    export default {
        outputs: { n: number() }, execute: () => ({ n: 7 }),
        display() {
            glance({ width: 1, height: 1, data: () => { while (true) Bun.sleepSync(1); } });
            return [];
        },
    }"#;
    live.register_at("sketch", sketch, None).unwrap();
    let mut show = |live: &mut gemma::LiveGraph, tick| {
        live.advance_to(Duration::from_millis(tick), 1).unwrap();
        live.prepare_preview(&cards, None, false)(&mut presenter).unwrap()
    };
    let frame = show(&mut live, 0);
    let dark = frame.displays["dark"].to_string();
    assert!(dark.contains("took longer"), "{dark}");
    assert!(frame.displays["lit"].to_string().contains("0,2,3,4"));
    let frame = show(&mut live, 1);
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["ink"]);
    assert!(frame.displays["dark"].to_string().contains("none"));
    assert!(frame.displays["lit"].to_string().contains("1,2,3,4"));

    let mut read = graph.clone();
    read.connections
        .push(common::wire(["ink", "image", "sum", "image"]));
    live.update(&read).unwrap();
    live.reset().unwrap();
    let frame = show(&mut live, 0);
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["ink"]);
    live.update(&graph).unwrap();
    live.reset().unwrap();
    live.refresh_at(&["ink".into()], Duration::ZERO).unwrap();
    for _ in 0..2 {
        let error = live.read_buffer("ink", "image", None).unwrap_err();
        assert!(error.to_string().contains("took longer"), "{error}");
    }
    graph.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&graph).unwrap();
    let frame = show(&mut live, 1);
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert!(
        frame.displays["dark"].to_string().contains("1,2,3,4"),
        "{}",
        frame.displays["dark"]
    );

    let graph = serde_json::from_value(json!({"nodes":{"sketch":{"kind":"sketch"}}})).unwrap();
    live.update(&graph).unwrap();
    let frame = look(&mut live, &["sketch".into()], None);
    let error = frame.displays["sketch"]["error"].as_str().unwrap();
    assert!(error.contains("It is drawn again"), "{error}");
    live.refresh(&["sketch".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["sketch"]["n"], 7);
}

fn complete(value: &mut Value, frame: &gemma::PreviewFrame) {
    let fill = |value: &mut Value| {
        if let Some(number) = value.as_u64() {
            *value = serde_json::from_str(frame.parts[&(number as u32)].get()).unwrap();
        }
    };
    if let Some(pixels) = value.get_mut("pixels") {
        if let Some(number) = pixels.as_u64() {
            let print = &frame.prints[&(number as u32)];
            assert_eq!([print[0], print[1], print[3]], [0, 0, 255]);
        }
        *pixels = Value::Null;
    }
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value) {
                    ("commands", Value::Array(commands)) => commands.iter_mut().for_each(fill),
                    (
                        "root" | "face" | "style" | "hover" | "active" | "armed" | "shut" | "image",
                        value,
                    ) if value.is_u64() => {
                        fill(value);
                        complete(value, frame);
                    }
                    (_, value) => complete(value, frame),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| complete(item, frame)),
        _ => {}
    }
}

#[tokio::test]
async fn frames_that_carry_only_changes_add_up_to_complete_ones() {
    let mut engine = editor();
    engine
        .register(
            "gauge",
            r##"export default {
                settings: { rate: setting(number(), 1), die: setting(boolean(), false), quit: setting(boolean(), false) },
                outputs:{level:number(), picture:texture(), note:string(), rows:any(), page:string()},
                execute({ die, rate }, last) { performance.now();
                    if (die) process.exit(1);
                    const level = (last.level ?? 0) + rate;
                    const shade = Math.floor(level / 3) * 20 % 240;
                    const rows = Array.from({length:90}, (_, i) => ({i, turn:Math.floor(level / 4), gap:null}));
                    return {level, note:"\0" + shade, rows, page:"\0".repeat(5000) + Math.floor(level / 5),
                        picture:{ width:1,height:1, data: new Uint8Array([shade,0,0,255]) }};
                },
                display({config, outputs}) {
                    if (config.quit) process.exit(1);
                    const level = outputs.level ?? 0, picture = outputs.picture;
                    const canvas = gp.canvas(({draw}) => {
                        for (let x = 0; x < 40; x += 5) draw.rect(x, 0, 1, 20, {fill:"#101010"});
                        draw.path(`M20 20L${level} 0`, {stroke:"#ffffff"});
                    }, {width:40, height:20});
                    return [
                        ui.fill({width:40, height:20}, gp.div().bg("#202020").child(canvas)),
                        ui.fill({width:4, height:4}, picture ? gp.image(picture, {width:4, height:4}) : gp.div()),
                        ui.field(gp.text((picture && glance(picture).data[0]) + outputs.note)),
                        ui.field(gp.text(outputs.rows?.[89].turn + "/" + outputs.page?.slice(5000))),
                        ui.readout({ output: "level" }),
                    ];
                },
            }"##,
        )
        .await
        .unwrap();
    let face = "export default {display: () => [ui.field(gp.text(String(performance.now())))]}";
    engine.register("face", face).await.unwrap();
    let lever =
        "export default {settings: { on: setting(boolean(), false) }, outputs:{on:boolean()}, execute: (given) => given,
        display: ({config}) => [ui.field(gp.text(String(config.on)))]}";
    engine.register("lever", lever).await.unwrap();
    engine
        .register("rising-edge", common::library_node("rising-edge"))
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "gauge":{"kind":"gauge"},
        "twin":{"kind":"gauge"},
        "lever":{"kind":"lever"},
        "edge":{"kind":"rising-edge","inputs":{"trigger":"lever.on"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut whole = gemma::Presenter::default();
    let mut steady = gemma::Presenter::default();
    let mut last: Option<gemma::PreviewFrame> = None;
    for frame in 0..40u32 {
        let config = &mut graph.nodes[0].config;
        config.insert("die".into(), json!(frame == 9));
        config.insert("quit".into(), json!(frame == 15));
        config.insert("rate".into(), json!(1 + frame / 20));
        let lever = graph.nodes.iter_mut().find(|node| node.id == "lever");
        lever
            .unwrap()
            .config
            .insert("on".into(), json!(frame % 8 > 3));
        if frame == 25 {
            graph.nodes.remove(1);
        }
        if frame == 30 {
            let mut twin = Node::new("twin", "gauge");
            twin.config.insert("rate".into(), json!(2));
            graph.nodes.push(twin);
        }
        let faces = 26..34;
        if frame == faces.start {
            graph.nodes.push(Node::new("face", "face"));
        }
        if frame == faces.end {
            graph.nodes.retain(|node| node.id != "face");
        }
        live.update(&graph).unwrap();
        if frame == 21 {
            live.install_ui(&format!("{}\n", embedded_ui())).unwrap();
        }
        let stepped = live.step();
        assert_eq!(stepped.is_err(), frame == 9, "{frame}");
        let ids: Vec<_> = graph
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .filter(|id| id != "twin" || frame % 5 > 1)
            .collect();
        let [from, to] = ["gauge", "twin"].map(|node| gemma::Endpoint {
            node: node.into(),
            port: "level".into(),
        });
        let wire = gemma::Connection::new(from, to);
        let inspect = (frame % 2 == 0).then_some(&wire);
        let layout = frame % 7 == 0;
        let expected = live.prepare_preview(&ids, inspect, layout);
        if frame % 6 == 5 {
            drop(live.prepare_frame(&ids, inspect, layout));
            continue;
        }
        let actual = live.prepare_frame(&ids, inspect, layout);
        let (expected, actual) = (expected(&mut whole), actual(&mut steady));
        if frame == 15 {
            assert!(expected.is_err() && actual.is_err());
            last = None;
            continue;
        }
        let (expected, actual) = (expected.unwrap(), actual.unwrap());
        assert_eq!(actual.errors, expected.errors);
        assert_eq!(actual.sample, expected.sample);
        assert_eq!(actual.shows_clock, faces.contains(&frame), "{frame}");
        assert_eq!(actual.animate || actual.shows_clock, expected.animate);
        assert_eq!(*actual.flowing, expected.flowing);
        assert_eq!(actual.late, [0, 10].contains(&frame), "{frame}");
        if actual.late {
            last = None;
            continue;
        }
        assert!(actual.displays.keys().eq(expected.displays.keys()));
        for (id, json) in &actual.displays {
            let mut display = serde_json::from_str(json.get()).unwrap();
            complete(&mut display, &actual);
            let mut whole = expected.displays[id].clone();
            complete(&mut whole, &actual);
            assert_eq!(display, whole, "{id} in frame {frame}");
            assert!(display.get("error").is_none(), "{display}");
        }
        if let Some(last) = &last {
            let same = |id: &str| Arc::ptr_eq(&last.displays[id], &actual.displays[id]);
            assert!(!same("gauge"));
            assert_eq!(same("lever"), frame % 4 != 0, "{frame}");
            let kept = last.parts.iter().filter(|(number, part)| {
                actual
                    .parts
                    .get(number)
                    .is_some_and(|now| Arc::ptr_eq(now, part))
            });
            assert!(kept.count() * 2 > actual.parts.len());
            assert!(actual.parts.len() < 400);
        }
        last = Some(actual);
    }
}

#[tokio::test]
async fn changed_scrolls_both_edges_even_when_no_frame_saw_the_pulse() {
    scrolls_both_edges("changed").await;
}

#[tokio::test]
async fn rising_edge_scrolls_both_edges_even_when_no_frame_saw_the_pulse() {
    scrolls_both_edges("rising-edge").await;
}

async fn scrolls_both_edges(detector: &str) {
    let mut engine = editor();
    for kind in ["fixed", detector] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let marked = detector != "changed";
    let input = if marked { "trigger" } else { "value" };
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "lever":{"kind":"fixed","settings":{"value":false}},
        "d":{"kind":detector,"inputs":{input:"lever.value"},"settings":{"hold":0.75}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::from_millis(999), 1000).unwrap();
    graph.nodes[0].config.insert("value".into(), json!(true));
    live.update(&graph).unwrap();
    let done = live.advance_to(Duration::from_secs(2), 1001).unwrap();
    assert!(done.reached);
    let (left, step) = if marked { (34., 0.041) } else { (14., 0.046) };
    let mut presenter = gemma::Presenter::default();
    let mut view = |ms| {
        let time = Duration::from_millis(ms);
        live.advance_to(time, 10_000).unwrap();
        let show = live.prepare_preview(&["d".into()], None, false);
        let display = show(&mut presenter).unwrap();
        let mut edges = Vec::new();
        let data = display.displays["d"].to_string();
        for path in regex::Regex::new(r#""d":"(M[^"]+)""#)
            .unwrap()
            .captures_iter(&data)
        {
            let mut last = None;
            let mut xs = vec![];
            for part in svgtypes::SimplifyingPathParser::from(&path[1]) {
                match part.unwrap() {
                    svgtypes::SimplePathSegment::MoveTo { x, .. } => last = Some(x),
                    svgtypes::SimplePathSegment::LineTo { x, .. } => {
                        if last == Some(x) && x > left {
                            xs.push(x);
                        }
                        last = Some(x);
                    }
                    _ => {}
                }
            }
            if !xs.is_empty() && xs.len() <= 2 && edges.last() != Some(&xs) {
                edges.push(xs);
            }
        }
        let arrows: Vec<f64> = regex::Regex::new(r"M([\d.]+) [\d.]+h10l-5")
            .unwrap()
            .captures_iter(&data)
            .map(|arrow| arrow[1].parse::<f64>().unwrap() + 5.)
            .collect();
        (edges, arrows)
    };
    let (first, arrows) = view(2000);
    assert_eq!(arrows, if marked { vec![first[0][0]] } else { vec![] });
    assert_eq!(first.len(), 2, "{first:?}");
    assert_eq!(first[0][0], first[1][0]);
    assert_eq!(first[1][1] - first[1][0], 750. * step);
    assert_eq!(view(2000).0, first);
    let (later, arrows) = view(2500);
    assert_eq!(first[0][0] - later[0][0], 500. * step);
    assert_eq!(arrows, if marked { vec![later[0][0]] } else { vec![] });
    assert_eq!(later[1][1] - later[1][0], 750. * step);
    assert_eq!(view(6000), (vec![], vec![]));
}

#[tokio::test]
async fn changed_keeps_its_history_when_a_cable_comes_or_goes() {
    keeps_its_history("changed", "value").await;
}

#[tokio::test]
async fn rising_edge_keeps_its_history_when_a_cable_comes_or_goes() {
    keeps_its_history("rising-edge", "trigger").await;
}

async fn keeps_its_history(detector: &str, input: &str) {
    let mut engine = editor();
    for kind in ["fixed", detector] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({
        "ticks":1000,
        "nodes":{
            "lever":{"kind":"fixed","settings":{"value":false}},
            "length":{"kind":"fixed","settings":{"value":0.75}},
            "d":{
                "kind":detector,
                "inputs":{input:"lever.value","hold":"length.value"},
                "settings":{"hold":0.75}
            }
        }
    }))
    .unwrap();
    let cables = graph.connections.clone();
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::from_millis(999), 1000).unwrap();
    graph.nodes[0].config.insert("value".into(), json!(true));
    live.update(&graph).unwrap();
    live.advance_to(Duration::from_secs(2), 1001).unwrap();
    let mut presenter = gemma::Presenter::default();
    let edits = [&cables[..1], &cables[..], &cables[1..], &[], &cables[..]];
    for (i, kept) in edits.into_iter().enumerate() {
        graph.connections = kept.to_vec();
        live.update(&graph).unwrap();
        let now = 2000 + 100 * i as u64;
        for ms in [now, now + 90] {
            let time = Duration::from_millis(ms);
            live.advance_to(time, 1000).unwrap();
            let show = live.prepare_preview(&["d".into()], None, false);
            let frame = show(&mut presenter).unwrap();
            let data = frame.displays["d"].to_string();
            for (edge, traces) in [(1000, 2), (1750, 1)] {
                let step = if detector == "changed" { 0.046 } else { 0.041 };
                let x = 198. - (ms - edge) as f64 * step;
                let paths = data.matches(&format!("H{x:.2}V")).count();
                assert_eq!(
                    paths,
                    2 * traces,
                    "{detector}, edit {i}, {edge} ms at {ms} ms"
                );
            }
        }
    }
}

#[tokio::test]
async fn two_movements_of_one_name_stay_apart() {
    let mut engine = editor();
    let source = "export default {
        outputs: {}, execute: () => ({}),
        display: () => [3, 0].map(place => ui.readout(instruments.travel('sink', place))),
    }";
    engine.register("moves", source).await.unwrap();
    let mut live = engine.live(&single("moves")).unwrap();
    let mut presenter = gemma::Presenter::default();
    presenter.motion = true;
    let show = live.prepare_preview(&["n".into()], None, false);
    let shown = show(&mut presenter).unwrap();
    let widgets = &shown.displays["n"]["widgets"];
    assert_eq!([0, 1].map(|i| figure(&widgets[i])[0]), ["3", "0"]);
}

#[tokio::test]
async fn a_dragged_part_moves_from_where_it_stands_and_a_cable_locks_it() {
    let mut engine = editor();
    engine
        .register("number", common::library_node("number"))
        .await
        .unwrap();
    engine
        .register(
            "fader",
            r#"
        export default {
            inputs: { level: input(number(), 0) },
            outputs: {}, execute: () => ({}),
            actions: { slide: ({ start, dx }) => ({ level: Math.max(0, Math.min(100, start.level + 100 * dx)) }) },
        }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "n":{"kind":"number","settings":{"value":0.5}},
        "other":{"kind":"fader"},
        "d":{"kind":"fader","inputs":{"level":"n.value"},"settings":{"level":100}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    type Step = (bool, f64, f64);
    let pull = |live: &mut gemma::LiveGraph, id: &str, part: &str, (begin, dx, dy): Step| {
        let event = json!({"gesture":"drag","x":0.5,"y":0.5,"dx":dx,"dy":dy,"begin":begin});
        json!(live.ui_action(id, part, &event).unwrap().values)
    };
    let drag = |live: &mut gemma::LiveGraph, id: &str, part: &str, dx: f64, dy: f64| {
        assert_eq!(
            pull(live, id, part, (true, 0., 0.)),
            json!({}),
            "{id} {part}"
        );
        pull(live, id, part, (false, dx, dy))
    };
    assert_eq!(drag(&mut live, "d", "slide", -9., -9.), json!({}));
    graph.connections.clear();
    live.update(&graph).unwrap();
    assert_eq!(drag(&mut live, "d", "slide", 9., 0.), json!({}));
    assert_eq!(drag(&mut live, "d", "slide", -9., 0.), json!({"level":0}));
    graph.nodes[2].config.insert("level".into(), json!(40));
    live.update(&graph).unwrap();
    assert_eq!(drag(&mut live, "d", "slide", 9., 0.), json!({"level":100}));
    let near = drag(&mut live, "d", "slide", 0.5, 0.);
    graph.nodes[2].config.insert("level".into(), json!(100));
    live.update(&graph).unwrap();
    assert_eq!(pull(&mut live, "d", "slide", (false, 0.5, 0.)), near);
    let moved = drag(&mut live, "d", "slide", -0.25, 0.);
    pull(&mut live, "other", "slide", (true, 0., 0.));
    assert_eq!(pull(&mut live, "d", "slide", (false, -0.25, 0.)), moved);
}

#[tokio::test]
async fn a_hand_moves_by_round_steps_and_lets_go_of_what_it_no_longer_names() {
    let mut engine = editor();
    engine
        .register(
            "hand",
            r#"export default {
                settings: { a: setting(number(), 0), b: setting(number(), 0) },
                actions: {
                    pull: ({ dx, moved, data: [from, by, limits] }) => ({ a: moved(from, dx, by, limits) }),
                    turn: ({ dx, turned, data }) => ({ a: turned(dx, data) }),
                    pick: ({ dx }) => dx ? { [dx < 0 ? "a" : "b"]: dx } : {},
                },
            }"#,
        )
        .await
        .unwrap();
    let mut hand = Hand::new(engine, single("hand"));
    for (action, way, fine, zoom, data, found) in [
        ("pull", 10., 1., 1., json!([0.13, 0.35]), 3.5),
        ("pull", 10., 1., 0.5, json!([0.13, 0.35]), 4.),
        ("pull", 10., 1., 4., json!([0.13, 0.35]), 3.6),
        ("pull", 10., 0.1, 1., json!([0.13, 0.35]), 3.65),
        ("pull", 0., 1., 1., json!([0.1234567, 0.35]), 0.1234567),
        ("pull", 2., 1., 1., json!([0, 1, {"stops":[0, 5]}]), 0.),
        ("pull", 3., 1., 1., json!([0, 1, {"stops":[0, 5]}]), 5.),
        ("pull", 2., 0.1, 1., json!([0, 1, {"stops":[0, 5]}]), 2.),
        ("pull", -44., 1., 1., json!([0, 1, {"stops":45}]), -45.),
        ("pull", -90., 1., 1., json!([0, 1, {"min":-7.7}]), -7.7),
        ("pull", 90., 1., 1., json!([0, 1, {"max":7.7}]), 7.7),
        ("turn", -91., 1., 1., json!(350), 270.),
        ("turn", 10.4, 1., 1., json!(721), 730.),
    ] {
        let mut event = json!({"gesture":"drag","begin":true,"zoom":zoom,"fine":fine,"data":data});
        hand.act(action, event.clone());
        event["begin"] = false.into();
        event["dx"] = way.into();
        hand.act(action, event.clone());
        assert_eq!(hand.setting("a").as_f64(), Some(found), "{event}");
    }
    for (way, a, b) in [([-5., 0.], -5, 2), ([5., 0.], 1, 5), ([0., 0.], 1, 2)] {
        hand.set(json!({"a":1,"b":2}));
        hand.drag("pick", [0., 0.], &[[-3., 0.], [3., 0.], way]);
        assert_eq!(
            [hand.setting("a"), hand.setting("b")],
            [&json!(a), &json!(b)]
        );
    }
}

#[tokio::test]
async fn a_press_uses_the_memory_of_the_display_that_offered_it() {
    let mut engine = editor();
    engine
        .register(
            "memory",
            r#"
        export default {
          settings: { n: setting(number(), 0) },
          execute: ({ n }) => ({ stored: n + 42 }),
          display: (_, last) => gp.text("Restore").onPress({ n: () => last.stored ?? -1 }),
        };"#,
        )
        .await
        .unwrap();
    let mut hand = Hand::new(engine, single("memory"));
    let frame = arrived(
        &mut hand.live,
        &mut gemma::Presenter::default(),
        &["n".into()],
    );
    let mut face = serde_json::from_str(frame.displays["n"].get()).unwrap();
    complete(&mut face, &frame);
    let press = face["widgets"][0]["root"]["press"]["name"]
        .as_str()
        .unwrap();
    hand.set(json!({"n": 7}));
    hand.act(press, json!({}));
    assert_eq!(hand.setting("n"), 42);
}

#[tokio::test]
async fn a_press_finds_the_face_as_the_one_before_left_it_and_a_pull_keeps_the_first() {
    let mut engine = editor();
    engine
        .register(
            "hand",
            r#"
        export default {
          inputs: { size: input(number(), 20), bars: () => optional(number()) },
          display: ({ size, bars }) => gp.div().children([
            gp.div().id("more").onPress({ size: size + 1 }),
            gp.div().id("wide").onDrag({ size: ({ dx }) => size + dx }),
            gp.div().id("bar").onPress({ bars: size }),
            ...Object.keys(bars).map(key => gp.div().id(key).onPress({ [key]: undefined })),
          ]),
        };"#,
        )
        .await
        .unwrap();
    let mut hand = Hand::new(engine, single("hand"));
    let press = &hand.grips("press")[0].0;
    for size in [21, 22, 23] {
        hand.act(press, json!({}));
        assert_eq!(hand.setting("size"), size);
    }
    let wide = &hand.grips("drag")[0].0;
    hand.drag(wide, [0., 0.], &[[5., 0.], [10., 0.]]);
    assert_eq!(hand.setting("size"), 33);
    for name in ["bars0", "bars1"] {
        let bar = &hand.grips("press")[1].0;
        hand.act(bar, json!({}));
        assert_eq!(hand.setting(name), 33);
    }
    let first = &hand.grips("press")[2].0;
    hand.act(first, json!({}));
    assert!(hand.setting("bars0").is_null());
}

#[tokio::test]
async fn a_drag_knows_what_came_in_when_it_began_and_what_comes_in_now() {
    let mut engine = editor();
    engine
        .register("number", common::library_node("number"))
        .await
        .unwrap();
    engine
        .register(
            "pad",
            r#"export default { settings: { seen: setting(array(any()), []) },
                inputs: { level: input(number(), 5), free: input(number(), 7) },
                actions: { move: ({ from, start, inputs, x }) => ({ seen: [from, start.level, inputs.level, start.free, x] }) },
            }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "n":{"kind":"number","settings":{"value":1}},
        "d":{"kind":"pad","inputs":{"level":"n.value"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["d".to_string()];
    live.refresh(&ids).unwrap();
    let drag = |live: &mut gemma::LiveGraph, x: f64, dx: f64, begin: bool| {
        let event = json!({"gesture":"drag","x":x,"y":0.25,"dx":dx,"dy":0,"begin":begin});
        json!(live.ui_action("d", "move", &event).unwrap().values)["seen"].clone()
    };
    let pressed = drag(&mut live, 0.5, 0., true);
    assert_eq!(pressed, json!([{"x":0.5,"y":0.25}, 1, 1, 7, 0.5]));
    graph.nodes[0].config.insert("value".into(), json!(2));
    live.update(&graph).unwrap();
    live.refresh(&ids).unwrap();
    let moved = drag(&mut live, 0.75, 0.25, false);
    assert_eq!(moved, json!([{"x":0.5,"y":0.25}, 1, 2, 7, 0.75]));
    let again = drag(&mut live, 0.1, 0., true);
    assert_eq!(again, json!([{"x":0.1,"y":0.25}, 2, 2, 7, 0.1]));
}

#[tokio::test]
async fn a_setting_that_only_the_card_reads_runs_nothing() {
    let mut engine = editor();
    let source = r#"
        let runs = 0;
        export default {
            settings: { size: setting(number(), 2), angle: setting(number(), 10) },
            outputs: { runs: number() },
            execute: ({ size }) => ({ runs: size && ++runs }),
            actions: { turn: ({ start, config, dx }) => ({ angle: start.angle + dx, size: config.angle }) },
            display: ({ config, outputs }) => [ui.field(gp.text(`${config.size} at ${config.angle}, run ${outputs.runs}`))],
        }"#;
    engine.register("solid", source).await.unwrap();
    let mut graph = single("solid");
    let mut live = engine.live(&graph).unwrap();
    let mut painter = gemma::Presenter::default();
    let mut shows = |live: &mut gemma::LiveGraph, words: &str| {
        live.step().unwrap();
        let ids = ["n".to_owned()];
        let card = live.prepare_preview(&ids, None, false)(&mut painter).unwrap();
        let card = card.displays["n"].to_string();
        assert!(card.contains(words), "{words}: {card}");
    };
    shows(&mut live, "2 at 10, run 1");
    let mut set = |live: &mut gemma::LiveGraph, name: &str, value: i64| {
        graph.nodes[0].config.insert(name.into(), json!(value));
        live.update(&graph).unwrap();
    };
    set(&mut live, "angle", 20);
    shows(&mut live, "2 at 20, run 1");
    let turn = |live: &mut gemma::LiveGraph, dx: i64| {
        let event = json!({"gesture":"drag","dx":dx,"dy":0,"begin":dx == 0});
        live.ui_action("n", "turn", &event).unwrap().values
    };
    turn(&mut live, 0);
    set(&mut live, "angle", 22);
    assert_eq!(json!(turn(&mut live, 5)), json!({"angle":25,"size":22}));
    set(&mut live, "size", 3);
    shows(&mut live, "3 at 22, run 2");
}

#[tokio::test]
async fn controls_held_at_once_keep_what_the_others_did() {
    let mut engine = editor();
    let source = r#"export default {
        settings: { levels: setting(any(), {}), turned: setting(array(number()), [0, 0]) },
        actions: {
            fade: ({ start: { levels }, data, dx }) => ({ levels: { ...levels, [data]: (levels[data] ?? 1) + dx } }),
            turn: ({ start: { turned }, data, dx }) => ({ turned: turned.map((n, i) => n + (i === data ? dx : dx / 2)) }),
        },
    }"#;
    engine.register("desk", source).await.unwrap();
    let mut graph = single("desk");
    let mut live = engine.live(&graph).unwrap();
    for (name, one, two) in [
        ("fade", json!("a"), json!("b")),
        ("turn", json!(0), json!(1)),
    ] {
        for (at, dx) in [
            (&one, 0),
            (&one, 4),
            (&two, 0),
            (&two, 2),
            (&one, 8),
            (&two, 6),
        ] {
            let event = json!({"gesture":"drag","dx":dx,"dy":0,"begin":dx == 0,"data":at});
            let changed = live.ui_action("n", name, &event).unwrap().values;
            graph.nodes[0].config.extend(changed);
            live.update(&graph).unwrap();
        }
    }
    let kept = json!(graph.nodes[0].config);
    assert_eq!(kept, json!({"levels":{"a":9,"b":7},"turned":[11,10]}));
}

#[tokio::test]
async fn a_control_edits_one_entry_of_a_list_and_shows_what_a_cable_brings() {
    let mut engine = editor();
    engine
        .register(
            "far",
            "export default { outputs: { list: array(vector(2)) }, execute: () => ({ list: [[1, 2], [3, 4], [5.5, 6]] }) }",
        )
        .await
        .unwrap();
    engine
        .register(
            "list",
            r#"export default { settings: { at: setting(number(), 1) },
                inputs: { points: input(array(vector(2)), [[10, 20], [30, 40]]) },
                display: ({ config }) => [ui.number("points", { path: [config.at, 0], label: "X" })],
            }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "far":{"kind":"far"},
        "n":{"kind":"list"}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".to_string()];
    let show = |live: &mut gemma::LiveGraph| {
        live.refresh(&ids).unwrap();
        look(live, &ids, None).displays["n"].clone()
    };
    let display = show(&mut live);
    assert_eq!(display["error"], Value::Null, "{display}");
    assert!(display.to_string().contains(r#""path":"/1/0""#));
    assert_eq!(figure(&display["widgets"][0]), ["30", "", "30"]);
    graph.nodes[1].config.insert("at".into(), json!(2));
    live.update(&graph).unwrap();
    assert_eq!(figure(&show(&mut live)["widgets"][0]), ["—", "", ""]);
    graph.connections = vec![common::wire(["far", "list", "n", "points"])];
    live.update(&graph).unwrap();
    let display = show(&mut live);
    assert_eq!(display["error"], Value::Null, "{display}");
    assert_eq!(figure(&display["widgets"][0]), ["5.5", "", ""]);
}

#[tokio::test]
async fn hourglass_finishes_its_cycle_after_delivery_and_ignores_bypass() {
    let mut engine = editor();
    for kind in ["fixed", "delay"] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let graph: Graph = serde_json::from_value(json!({"nodes":{
        "source":{"kind":"fixed","settings":{"value":1}},
        "d":{"kind":"delay","inputs":{"value":"source.value"},"settings":{"delay":2.1}},
        "idle":{"kind":"delay","inputs":{"value":"source.value"},"settings":{"delay":0}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut presenter = gemma::Presenter::default();
    let ids = ["d".into(), "idle".into()];
    let mut view = |ms| {
        assert!(
            live.advance_to(Duration::from_millis(ms), 5000)
                .unwrap()
                .reached
        );
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        let face = |id: &str| {
            let display = &frame.displays[id];
            assert!(display["error"].is_null(), "{display}");
            let canvas = &display["widgets"][0]["face"]["children"][0]["canvas"];
            assert!(canvas["commands"].is_array(), "{display}");
            canvas.clone()
        };
        (face("d"), face("idle"))
    };
    let (start, idle) = view(0);
    let flip = view(150).0;
    let (mid, bypass) = view(450);
    assert_eq!(idle, bypass);
    assert_ne!(start, mid);
    assert_eq!(view(450).0, mid);
    assert_ne!(flip, mid);
    assert_eq!(start, idle);
    let grains = |face: &Value| {
        face["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|part| {
                let radius = part["radius"].as_f64()?;
                (part["width"].as_f64()? == 2. * radius && part["height"].as_f64()? == 2. * radius)
                    .then(|| part["y"].as_f64().unwrap())
            })
            .collect::<Vec<_>>()
    };
    let resting = grains(&idle);
    let neck = idle["height"].as_f64().unwrap() / 2.;
    assert!(!resting.is_empty() && resting.iter().all(|&top| top > neck));
    assert_eq!(grains(&flip).len(), resting.len());
    assert_eq!(grains(&mid).len(), resting.len());
    assert!(grains(&mid).iter().any(|&top| top < neck));
    assert_eq!(view(1650).0, mid);
    assert_ne!(view(2100).0, idle);
    assert_eq!(view(2400).0, idle);
}

#[tokio::test]
async fn a_growing_card_places_its_inputs_and_keeps_their_values_through_an_edit() {
    let mut engine = editor();
    engine
        .register("list", common::library_node("list"))
        .await
        .unwrap();
    engine
        .register(
            "n",
            "export default {outputs:{v:number(),none:number()},execute:()=>({v:0.35,none:null})}",
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":{
        "n":{"kind":"n"},
        "v":{"kind":"list","inputs":{"in0":"n.v","in1":"n.none","in2":"n.v"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let display = &look(&mut live, &["v".into()], None).displays["v"];
    assert_eq!(display["error"], Value::Null, "{display}");
    let text = display.to_string();
    for socket in ["in0", "in1", "in2", "in"] {
        assert_eq!(text.matches(&format!(r#""input":"{socket}""#)).count(), 1);
    }
    let jackets = |text: &str| {
        ["#d2584a", "#3f9d68", "#59656a", "#4a86cc"].map(|jacket| text.matches(jacket).count())
    };
    assert_eq!(jackets(&text), [1, 0, 1, 1]);
    graph.connections.push(common::wire(["n", "v", "v", "in3"]));
    live.update(&graph).unwrap();
    let face = live.prepare_preview(&["v".into()], None, true);
    let face = face(&mut gemma::Presenter::default()).unwrap();
    assert_eq!(jackets(&face.displays["v"].to_string()), [1, 0, 2, 1]);
}

#[tokio::test]
async fn repeat_labels_show_every_sample_to_three_digits() {
    let mut engine = editor();
    let source = format!(
        "import repeat from {:?};
        export default {{ ...repeat, inputs: {{ ...repeat.inputs, list: input(array(number()), []) }} }};",
        common::node_file("repeat"),
    );
    engine.register("repeat", source).await.unwrap();
    let mut graph = single("repeat");
    let mut live = engine.live(&graph).unwrap();
    for (samples, copies, labels) in [
        (json!([10.5, 20.5, 30.5]), 2, ["10.5", "20.5", "30.5"]),
        (json!([-0.35, 0.8, 100.25]), 3, ["-.35", ".8", "100"]),
        (json!([0.25, 1e300, -4e-9]), 1, ["0.25", "1e300", "-4e-9"]),
        (json!([12345, 1.5, 999]), 1, ["12345", "1.5", "999"]),
    ] {
        graph.nodes[0].config.insert("list".into(), samples);
        graph.nodes[0].config.insert("count".into(), json!(copies));
        live.update(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let display = look(&mut live, &["n".into()], None).displays["n"].to_string();
        for label in labels {
            let prints = display.matches(&format!(r#""text":"{label}""#)).count();
            assert_eq!(prints, 1 + copies, "{label}: {display}");
        }
    }
}

#[tokio::test]
async fn times_are_read_in_every_form_and_come_back_exact() {
    let mut engine = editor();
    engine
        .register(
            "timer",
            r#"export default {
        settings: { time: setting(number({ unit: "s" }), 1) },display: () => [ui.number("time",{ min:0.00001 })]
    }"#,
        )
        .await
        .unwrap();
    let mut graph = single("timer");
    let mut live = engine.live(&graph).unwrap();
    for (time, text, unit, pulled) in [
        (0.0000375, "0.0375", "ms", 0.001),
        (0.999, "999", "ms", 1.005),
        (1., "1", "s", 1.01),
        (59.999, "59.999", "s", 60.5),
        (59.9999, "1:00", "", 60.5),
        (90.5, "1:30.5", "", 91.),
        (3600., "1:00:00", "", 3620.),
        (97845.678, "27:10:45.678", "", 98500.),
    ] {
        graph.nodes[0].config.insert("time".into(), json!(time));
        live.update(&graph).unwrap();
        let frame = look(&mut live, &["n".into()], None);
        let shown = figure(&frame.displays["n"]["widgets"][0]);
        assert_eq!(shown[..2], [text, unit]);
        let mut edit = |mut gesture: Value| {
            gesture["binding"] = "time".into();
            gesture["begin"] = true.into();
            gesture["rules"] = json!({"profile":"duration","min":0.00001});
            let changed = live.ui_action("n", "$gemma.edit", &gesture);
            changed.map(|deed| {
                deed.values
                    .get("time")
                    .map_or(time, |n| n.as_f64().unwrap())
            })
        };
        assert_eq!(edit(json!({"text":shown[2]})).unwrap(), time);
        let pull = |pixels: u32| json!({"pixels":pixels, "room":100, "fine":1});
        assert_eq!(edit(pull(0)).unwrap(), time);
        assert_eq!(edit(pull(2)).unwrap(), pulled);
        for (text, expected) in [
            ("1:30.5", 90.5),
            ("00:01:30.500", 90.5),
            ("1.5 MIN", 90.),
            ("2m", 120.),
            ("0.5h", 1800.),
            ("1d", 86400.),
            ("3.7 ms", 0.0037),
            ("0", 0.00001),
        ] {
            assert_eq!(edit(json!({"text":text})).unwrap(), expected, "{text}");
        }
        for text in ["1:60", "1:60:00", "1::00", "1mi", "1xs"] {
            assert!(edit(json!({"text":text})).is_err(), "{text}");
        }
    }
}

#[tokio::test]
async fn a_dragged_number_lands_on_round_values() {
    let mut engine = editor();
    engine
        .register(
            "n",
            "export default { settings: { x: setting(number(), -1) }, }",
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    let third = 1. / 3.;
    for (rules, initial, pixels, fine, expected) in [
        (json!({}), 3., 40., 1., 5.),
        (json!({}), 1000., 1., 1., 1010.),
        (json!({}), 1000., 1., 0.1, 1001.),
        (json!({}), 1001.25, 2., 1., 1010.),
        (json!({}), third, 1., 1., 0.34),
        (json!({"min":0,"max":1}), 0.5, 25., 1., 0.75),
        (json!({"min":0,"max":1}), 0., 100., 1., 1.),
        (json!({"min":0,"max":1}), 5., 25., 1., 5.),
        (json!({"min":0,"max":1}), 5., -25., 1., 0.75),
        (
            json!({"min":1,"max":65535,"profile":"integer"}),
            80.,
            8.,
            1.,
            82.,
        ),
        (json!({"profile":"percentage"}), 0.5, 20., 1., 0.6),
        (json!({"step":1,"unit":"°"}), 0., 6., 1., 3.),
        (json!({"step":1,"unit":"°"}), 0., 88., 1., 45.),
        (json!({"step":1,"unit":"°"}), 45., 2., 1., 46.),
    ] {
        let mut rules = rules;
        rules["from"] = json!(initial);
        let edit = json!({"binding":"x", "rules":rules, "pixels":pixels, "room":100, "fine":fine});
        assert_eq!(
            live.ui_action("n", "$gemma.edit", &edit).unwrap().values["x"].as_f64(),
            Some(expected),
            "{edit}"
        );
    }
}

#[tokio::test]
async fn number_profiles_reload_in_the_presenter_and_live_editor() {
    let mut engine = editor();
    engine
        .register(
            "gain",
            r#"export default {
        settings: { level: setting(number(), 2) },display:({config})=>[ui.number("level",{format:"gain"}),ui.readout(config.level,{format:"gain"})]
    }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("gain")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for factor in [3, 5] {
        let source = format!(
            r#"{}
          numberProfiles.gain = {{
            format: n => ({{text:String(n*{factor}),unit:"db"}}),
            parse: text => Number(text)/{factor},
            least: () => {factor}
          }};"#,
            embedded_ui()
        );
        live.install_ui(&source).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let shown = &frame.displays["n"]["widgets"];
        let text = (2 * factor).to_string();
        assert_eq!(figure(&shown[0]), [text.as_str(), "db", &text]);
        assert_eq!(figure(&shown[1]), [text.as_str(), "db", ""]);
        let mut edit = |mut gesture: Value| {
            gesture["binding"] = "level".into();
            gesture["rules"] = json!({"profile":"gain"});
            live.ui_action("n", "$gemma.edit", &gesture)
        };
        assert_eq!(
            edit(json!({"text":"30"})).unwrap().values["level"],
            30 / factor
        );
        let pull = json!({"begin":true,"pixels":4,"room":100,"fine":1});
        let pulled = edit(pull).unwrap().values["level"].as_f64().unwrap();
        assert!(pulled > 2. && pulled % f64::from(factor) == 0., "{pulled}");
        assert!(edit(json!({"text":"bad"})).is_err());
    }
}

#[tokio::test]
async fn number_profiles_preserve_edit_tokens_and_numeric_types() {
    let mut engine = editor();
    engine
        .register(
            "fields",
            r#"export default {
      settings: {
        level: setting(number(), 1.23456789012345),
        ratio: setting(number({ unit: "%" }), 0.29),
        time: setting(number({ unit: "s" }), 0.000001),
        count: setting(number({ step: 1, span: [0,50] }), 32.5),
        big: setting(number(), 1e120),
        tiny: setting(number(), -1e-110),
        items: setting(array(number()), [0.123456789]),
        sum: setting(number(), 0.1+0.2),
        point: setting(vector(2, { step: 1, min: 0.5, max: 5 }), [2.5, 0]),
      },
      display: () => [
        ui.number("level"), ui.number("ratio"),
        ui.number("time"), ui.number("count"),
        ui.number("big"), ui.number("tiny"), ui.number("items",{path:[0]}), ui.number("sum"),
        ui.number("point", {path:[0]})
      ]
    }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("fields")).unwrap();
    let frame = look(&mut live, &["n".into()], None);
    let d = &frame.displays["n"];
    assert_eq!(d["error"], Value::Null, "{d}");
    let w = &d["widgets"];
    let shown = [
        "1.2346", "29", "0.001", "32.5", "1e120", "-1e-110", "0.1235",
    ];
    for (i, text) in shown.into_iter().enumerate() {
        assert_eq!(figure(&w[i])[0], text);
    }
    assert_eq!(figure(&w[1]), ["29", "%", "29"]);
    assert_eq!(figure(&w[7]), ["0.3", "", "0.3"]);
    for i in 0..shown.len() {
        let typed = &w[i]["root"]["edit"];
        let changed = live.ui_action("n", "$gemma.edit", typed).unwrap().values;
        assert!(changed.is_empty(), "{changed:?}");
    }
    assert_eq!(figure(&w[8])[0], "2.5");
    for (i, text, expected) in [
        (3, "405.7", json!({"count":405.7})),
        (8, "3.7", json!({"point":[3.7,0.5]})),
        (8, "7", json!({"point":[5,0.5]})),
    ] {
        let mut edit = w[i]["root"]["edit"].clone();
        edit["text"] = json!(text);
        let changed = live.ui_action("n", "$gemma.edit", &edit).unwrap().values;
        assert_eq!(json!(changed), expected);
    }
    let parts = w[3]["root"]["children"].as_array().unwrap();
    let mut ruler = parts.last().unwrap()["drag"].clone();
    ruler["at"] = json!(0.4637);
    for (fine, expected) in [(1., json!(23)), (0.1, json!(23.2))] {
        ruler["fine"] = json!(fine);
        let changed = live.ui_action("n", "$gemma.edit", &ruler).unwrap().values;
        assert_eq!(json!(changed), json!({"count":expected}));
    }
}

#[tokio::test]
async fn a_card_can_go_without_a_failed_picture_but_never_hides_an_error() {
    let ink = r#"export default {
        settings: { torn: setting(boolean(), true) }, outputs: { image: texture() },
        execute: ({ torn }) => ({ image: { width: 1, height: 1, data: () => {
            if (torn) throw Error("torn ink");
            return new Uint8Array([1, 2, 3, 4]);
        } } }),
    }"#;
    let card = |extra: &str, body: &str| {
        format!(
            r#"export default {{ {extra}
                settings: {{ gain: setting(number(), 1) }}, inputs: {{ image: texture() }},
                display({{ ports }}) {{
                    const image = ports.image.value, tell = () => instruments.faultOf(image)?.split("\n")[0] ?? glance(image).data.join();
                    {body}
                }},
            }}"#
        )
    };
    let own = "{ width: 1, height: 1, data: () => { throw Error('own slip'); } }";
    let cards = [
        ("body", "", "return [ui.field(gp.text(tell())), ui.number('gain')];".into()),
        ("face", "", "return [ui.number('gain'), ui.fixed(60, 20, instruments.face(60, 20, p => { p.text(tell(), 0, 9, '#ffffff', 9); }))];".into()),
        ("slip", "", "tell(); return [ui.field(gp.text(nothing))];".into()),
        ("own", "", format!("return [ui.field(gp.text(instruments.faultOf({own})))];")),
    ];
    let mut engine = editor();
    engine.register("ink", ink).await.unwrap();
    for (kind, extra, body) in &cards {
        engine.register(kind, card(extra, body)).await.unwrap();
    }
    let execute = "export default { inputs: { image: texture() }, outputs: { n: number() },
        execute: ({ image }) => ({ n: instruments.faultOf(image) ? 1 : 0 }) }";
    engine.register("execute", execute).await.unwrap();
    let ids: Vec<String> = (cards.iter().map(|card| card.0))
        .chain(["execute"])
        .map(String::from)
        .collect();
    let graph = |torn: bool| -> Graph {
        let fed = |id: &String| {
            let node = json!({"kind":id,"inputs":{"image":"ink.image"}});
            (id.clone(), node)
        };
        let mut nodes: Value = ids.iter().map(fed).collect();
        nodes["ink"] = json!({"kind":"ink","settings":{"torn":torn}});
        serde_json::from_value(json!({"nodes":nodes})).unwrap()
    };
    let mut live = engine.live(&graph(true)).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut show = |live: &mut gemma::LiveGraph| {
        live.refresh(&ids).unwrap();
        live.prepare_preview(&ids, None, false)(&mut presenter).unwrap()
    };
    for torn in [true, false, true] {
        live.update(&graph(torn)).unwrap();
        for _ in 0..2 {
            let frame = show(&mut live);
            let shown = &frame.displays;
            for id in ["body", "face"] {
                let (card, reason) = (&shown[id], &shown[id]["media_error"]);
                assert_eq!(card["error"], Value::Null, "{id}: {card}");
                let all = card.to_string();
                assert!(all.contains("\"gain\""), "{id}: {all}");
                assert!(
                    all.contains(if torn { "torn ink" } else { "1,2,3,4" }),
                    "{id}: {all}"
                );
                match reason.as_str() {
                    Some(trace) => assert!(
                        torn && trace.contains("torn ink") && trace.contains("\n    at "),
                        "{trace}"
                    ),
                    None => assert!(!torn && reason.is_null(), "{id}: {reason}"),
                }
            }
            for (id, error) in [("slip", "nothing"), ("own", "own slip")] {
                let found = shown[id]["error"].as_str().unwrap_or_default();
                assert!(found.contains(error), "{id}: {}", shown[id]);
                assert_eq!(shown[id]["widgets"], json!([]), "{id}");
            }
            let here =
                look(&mut live, &["body".into()], None).displays["body"]["media_error"].clone();
            assert_eq!(here.to_string().contains("torn ink"), torn, "{here}");
            assert_eq!(!shown["slip"]["media_error"].is_null(), torn);
            assert!(shown["own"]["media_error"].is_null());
            let error = &frame.errors["execute"];
            assert!(error.contains("only a display can go on"), "{error}");
        }
    }
}

#[tokio::test]
async fn a_card_holds_any_number_of_jacks_on_one_widget() {
    let mut engine = editor();
    engine
        .register(
            "bank",
            r#"
        export default {
          inputs: { list: () => input(optional(number()), null) },
          display: ({ ports }) => [ports.list.reduce((part, { name }) => ui.ports(part, { input: name }), ui.field(gp.text("Bank")))],
        }
    "#,
        )
        .await
        .unwrap();
    let mut graph = single("bank");
    graph.nodes[0].open = (0..300).map(|i| format!("list{i}")).collect();
    let mut live = engine.live(&graph).unwrap();
    let display = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(display["error"].is_null(), "{display}");
    let widget = &display["widgets"][0];
    assert_eq!(widget["ends"].as_array().unwrap().len(), 300);
    assert_eq!(widget["widget"]["type"], "surface");
}
