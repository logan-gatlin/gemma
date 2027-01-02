use crate::fixture::Fixture;
use crate::{
    common,
    hand::Hand,
    patience::{LONG, until},
    shown::look,
};
use gemma::{Engine, Graph, Node, embedded_ui};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

fn editor() -> Engine {
    Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap()
}

fn figure(part: &Value) -> [&str; 3] {
    let number = &part["children"][0];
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

#[test]
fn a_page_of_cards_drawn_one_by_one_leaves_the_next_frame_as_it_was() {
    let mut engine = editor();
    engine
        .fixture("number", common::library_node("number"))
        .unwrap();
    let graph = json!({"nodes": {"a": {"kind": "number"}, "b": {"kind": "number"}, "c": {"kind": "number"}}});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let mut presenter = gemma::Presenter::default();
    let seen = ["a".to_owned()];
    let before = arrived(&mut live, &mut presenter, &seen);
    let mut left: Vec<_> = ["a", "b", "c"].map(str::to_owned).into();
    let mut page: Option<gemma::PreviewFrame> = None;
    for rest in [1, 0] {
        let (piece, more) = live.page(&left, Some(Duration::ZERO), rest == 1).unwrap();
        assert_eq!(more.len(), rest);
        left = more;
        match &mut page {
            Some(page) => page.join(piece),
            None => page = Some(piece),
        }
    }
    let page = page.unwrap();
    assert!(page.displays.keys().eq(["a", "b", "c"]));
    let after = arrived(&mut live, &mut presenter, &seen);
    assert_eq!(after.displays["a"].get(), before.displays["a"].get());
    assert_eq!(page.displays["a"].get(), before.displays["a"].get());
}

#[test]
fn a_project_picture_includes_the_latest_time_on_a_hidden_card() {
    let mut engine = editor();
    engine
        .fixture(
            "timer",
            r#"export default class {
                static test = 'out t:number';
                execute() { return { t: performance.now() }; }
                display(_, result) { return gp.text(result?.t ?? 0); }
            }"#,
        )
        .unwrap();
    let mut live = engine.live(&single("timer")).unwrap();
    let mut presenter = gemma::Presenter::default();
    let ids = ["n".to_owned()];
    live.advance_to(Duration::ZERO, 1).unwrap();
    live.step().unwrap();
    let first = arrived(&mut live, &mut presenter, &ids);
    arrived(&mut live, &mut presenter, &[]);
    live.step().unwrap();
    let (page, _) = live.page(&ids, None, true).unwrap();
    let current = arrived(&mut live, &mut presenter, &ids);
    let time =
        |frame: &gemma::PreviewFrame| common::face(frame, "n")["card"]["root"]["text"].clone();
    assert_ne!(time(&first), time(&current));
    assert_eq!(time(&page), time(&current));
}

#[test]
fn a_card_in_view_is_drawn_though_the_pieces_of_a_page_stop() {
    let mut engine = editor();
    engine
        .fixture("number", common::library_node("number"))
        .unwrap();
    let graph = json!({"nodes": {"a": {"kind": "number"}, "b": {"kind": "number"}}});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut shows = |live: &mut gemma::LiveGraph| {
        let view = gemma::PreviewView {
            rate: Some(1.),
            ..Default::default()
        };
        let draw = live.prepare_changes(["a".into()].into(), None, false, view, basis.ticket());
        let frame = draw(&mut presenter).unwrap();
        basis.update(frame.basis);
        frame.displays.contains_key("a")
    };
    assert!(!shows(&mut live));
    let all = ["a", "b"].map(str::to_owned);
    live.page(&all, Some(Duration::ZERO), true).unwrap();
    assert!((1..=40).any(|tick| {
        live.play_to(Duration::from_secs(tick) / 60).unwrap();
        shows(&mut live)
    }));
}

#[test]
fn a_preview_without_a_guest_omits_hand_details() {
    let mut engine = editor();
    engine
        .fixture("button", common::library_node("button"))
        .unwrap();
    let mut live = engine.live(&single("button")).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let frame = look(&mut live, &["n".into()], None);
    let text = frame.displays["n"].to_string();
    assert!(text.contains("press"), "{text}");
    assert!(
        !text.contains("\"limits\"") && !text.contains("\"sets\""),
        "{text}"
    );
}

#[test]
fn nested_elements_share_the_validation_of_ports_and_actions() {
    let mut engine = editor();
    engine
        .fixture(
            "bad",
            r#"
        export default class {
          bad = 0;
          flag = true;
          static test = 'fields bad:{"type":"number","unit":"%"} flag:boolean; in bad flag a:number; out v:number';
          execute() { return {v:3}; }
          display({ bad }) {
            const field = gp.text("a");
            switch(bad) {
              case 1: field.ports({input:"a"}).ports({input:"a"}); break;
              case 2: field.ports({output:"wrong"}); break;
              case 3: field.ports({input:"a",at:1.01}); break;
              case 4: field.ports({}); break;
              case 5: field.onPress({unknown: true}); break;
              case 6: return [field];
              case 7: return gp.canvas(async () => {}, {width:12,height:12});
              case 8: field.edit("bad", {min:3,max:2}); break;
              default: field.ports({input:"a",output:"v"}).onPress({flag:false});
            }
            return gp.div().child(field);
          }
      }"#,
        ).unwrap();
    let reasons = [
        "",
        "duplicate input",
        "unknown output",
        "position from 0 to 1",
        "expected an input or output",
        "unknown setting",
        "expected a box",
        "must be synchronous",
        "finite limits",
    ];
    let nodes = (0..reasons.len())
        .map(|i| (format!("n{i}"), json!({"kind":"bad","values":{"bad":i}})))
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

#[test]
fn actions_propose_atomic_patches_and_cannot_overwrite_driven_inputs() {
    let mut engine = editor();
    engine
        .fixture(
            "source",
            "export default class { static test = 'out out:number'; execute() { return {out:0.75}; } }",
        ).unwrap();
    engine
        .fixture(
            "pad",
            r#"
        export default class {
          count = 0;
          level = 0.1;
          tint = [0,0.2,0,1];
          static test = 'fields count:number level:number tint:color; in count level tint';
          display({ count, tint }) {
            return gp.text("Move").onDrag(event => {
              if (!Object.isFrozen(event) || !Object.isFrozen(tint)) throw Error("mutable input");
              return { level: event.x, tint: [event.x, event.y, 1, 1], count: count + 1 };
            });
          }
      }"#,
        )
        .unwrap();
    let graph = serde_json::from_value(json!({"nodes":{
        "src":{"kind":"source"},
        "pad":{"kind":"pad","inputs":{"level":"src.out"}}
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let event = json!({"x":0.4,"y":0.7,"gesture":"drag","fine":0.1});
    let display = &look(&mut live, &["pad".into()], None).displays["pad"];
    let drag = display["card"]["root"]["drag"]["name"].as_str().unwrap();
    let patch = live.ui_action("pad", drag, &event).unwrap().values;
    assert_eq!(
        serde_json::to_value(&patch).unwrap(),
        json!({"tint":[0.4,0.7,1,1],"count":1})
    );
    assert_eq!(live.interfaces()["pad"].config["count"], 0);
}

#[test]
fn a_card_says_which_value_a_typed_text_stands_for() {
    let mut engine = editor();
    engine
        .fixture(
            "cells",
            r#"
        export default class {
          title = "Old";
          words = ["one","two"];
          amounts = [1.5,0.25];
          ink = [0,0,0];
          tints = [];
          turns = 2;
          static test = 'fields title:string words:string[] amounts:number[] ink:number[] tint?:unknown tints:unknown[] turns:number size?:unknown; in title words amounts ink tint? tints turns size?';
          display({title, words, amounts}) { return gp.row().children([
            gp.text(title).edit("title"),
            ...words.map((word, i) => gp.text(word).edit("words", { path:[i], below:[i + 1] })),
            ...amounts.map((n, i) => gp.text(n).edit("amounts", { path:[i], format:"percentage", min:0, max:2 })),
            gp.text("Twice").edit("turns", { text:"2" }),
            gp.text("Black").edit("ink", { text:"000000" }),
          ]); }
      }"#,
        ).unwrap();
    let mut live = engine.live(&single("cells")).unwrap();
    let display = &look(&mut live, &["n".into()], None).displays["n"];
    let cells = display["card"]["root"]["children"].as_array().unwrap();
    let rules = json!({"profile":"percentage","min":0,"max":2});
    assert_eq!(cells[0]["edit"], json!({"binding":"title","text":"Old"}));
    assert_eq!(
        cells[2]["edit"],
        json!({"binding":"words","path":"/1","below":"/2","text":"two"})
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
    let mut act =
        |name: &str, event: Value| json!(live.ui_action("n", name, &event).unwrap().values);
    let typed = json!({"gesture":"type","begin":true,"binding":"title","path":"","rules":null,"text":"New"});
    assert_eq!(act("$gemma.edit", typed), json!({"title":"New"}));
    let typed = json!({"gesture":"type","begin":true,"binding":"amounts","path":"/1","rules":rules,"text":"300"});
    assert_eq!(act("$gemma.edit", typed), json!({"amounts":[1.5,2]}));
    let typed = |binding: &str, path: &str, rules: Value, text: &str| json!({"gesture":"type","begin":true,"binding":binding,"path":path,"rules":rules,"text":text});
    for (path, rules, text, patch) in [
        ("tint", Value::Null, "", json!({})),
        ("tint", Value::Null, "#F00", json!({"tint":[1,0,0,1]})),
        (
            "tints/1",
            Value::Null,
            "#0F0",
            json!({"tints":[null,[0,1,0,1]]}),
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

#[test]
fn a_field_shows_the_value_of_the_file_that_its_input_refuses() {
    let mut engine = editor();
    let source = r#"
        export default class {
          count = 3;
          move = [1, 2, 3];
          way = "In turn";
          word = "good";
          static test = 'fields count:number(,9) move:vector3 way:{"type":"choice","union":[{"type":"literal","literal":"In\u0020turn"},{"type":"literal","literal":"Together"}]} word:string; in count move way word; out sum:number';
          execute({count}) { return { sum: count }; }
          display({word}) { return gp.row().children([
            gp.text("").edit("count"), ...[0,1,2].map(i=>gp.text("").edit("move", { path: [i] })),
            gp.text(word).edit("word"),
          ]); }
      }"#;
    engine.fixture("held", source).unwrap();
    let mut graph = single("held");
    let held =
        json!({"count": "seven", "move": [4, "x"], "way": "Back", "word": "bad", "none": null});
    graph.nodes[0].config = serde_json::from_value(held).unwrap();
    let mut live = engine.live(&graph).unwrap();
    assert_eq!(live.interfaces()["n"].config["count"], 3);
    let face = &look(&mut live, &["n".into()], None).displays["n"];
    let fields = &face["card"]["root"]["children"];
    assert_eq!(fields[0]["edit"]["text"], "seven", "{face}");
    assert_eq!(fields[2]["edit"]["text"], "x");
    assert_eq!(fields[4]["edit"]["text"], "bad");
    let mut typed = |binding: &str, path: &str, rules: Value, text: &str| {
        let event = json!({"gesture":"type","begin":true,"binding":binding,"path":path,"rules":rules,"text":text});
        json!(live.ui_action("n", "$gemma.edit", &event).unwrap().values)
    };
    let first = typed("word", "", Value::Null, "good");
    assert_eq!(first, json!({"word": "good"}));
    assert_eq!(typed("word", "", Value::Null, "bad"), json!({}));
    let one = typed("move", "/1", json!({}), "9");
    assert_eq!(one, json!({"move": [4, 9, 3]}));
}

#[test]
fn an_unset_address_can_be_picked_or_typed() {
    let mut engine = editor();
    engine
        .fixture(
            "reader",
            r#"export default class {
                mic = "";
                speaker = "sound:";
                static test = 'fields file?:address(.txt) mic:address(sound:) speaker:{"type":"address","address":"sound:","save":true}; in file? mic speaker';
            }"#,
        ).unwrap();
    let mut live = engine.live(&single("reader")).unwrap();
    assert!(!live.interfaces()["n"].config.contains_key("file"));
    let card = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(card["error"].is_null(), "{card}");
    assert!(card.to_string().contains(r#""type":"file""#));
    assert!(card.to_string().contains(r#""text":"No device""#));
    assert!(card.to_string().contains(r#""text":"System default""#));
    let typed = json!({"gesture":"type","begin":true,"binding":"file","path":"","text":"a.txt"});
    let edit = live.ui_action("n", "$gemma.edit", &typed).unwrap();
    assert_eq!(edit.values["file"], "a.txt");
}

#[test]
fn an_address_field_keeps_its_picker_and_its_resources_without_a_port() {
    let mut engine = editor();
    engine
        .fixture(
            "reader",
            r#"import { field, plate } from "@gemma/ui";
            export default class {
                static test = 'fields file:address(.txt) channel:{"type":"address","address":"channel:","save":true} device:{"type":"address","address":"midi:","save":true} speaker:{"type":"address","address":"sound:","save":true} folder:address(/) note:string';
                file = ""; channel = ""; device = ""; speaker = ""; folder = ""; note = "";
                display() { return plate(field("device"), field("file"), field("folder")); }
            }"#,
        ).unwrap();
    let graph = serde_json::from_value(json!({"nodes":{"n":{"kind":"reader","values":{
        "file":"missing.txt", "speaker":"sound:Desk", "device":"midi:Desk",
        "channel":"channel:Here", "note":"absent.txt", "folder":"tests/"
    }}}}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let spec = &live.interfaces()["n"];
    assert!(spec.inputs.is_empty());
    assert_eq!(spec.files.len(), 2);
    assert_eq!(spec.files[0].key, "file");
    assert_eq!(spec.files[0].endings, ["txt"]);
    assert_eq!(spec.files[1].key, "folder");
    assert_eq!(spec.files[1].role, gemma::FileRole::Folder);
    assert!(spec.channels["channel"]);
    assert_eq!(spec.speakers, ["sound:Desk"]);
    let card = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(card["error"].is_null(), "{card}");
    let card = card.to_string();
    for part in [
        r#""of":"midi""#,
        r#""type":"file""#,
        r#""type":"folder""#,
        r#""address":"midi:""#,
    ] {
        assert!(card.contains(part), "missing {part} in {card}");
    }
    let typed = json!({"gesture":"type","begin":true,"binding":"device","path":"","text":"New Desk","rules":{"address":"midi:","words":true}});
    let edit = live.ui_action("n", "$gemma.edit", &typed).unwrap();
    assert_eq!(edit.values["device"], "midi:New Desk");
}

#[test]
fn a_local_list_of_points_has_a_count_only_on_the_output() {
    let mut engine = editor();
    engine
        .fixture(
            "point",
            r#"export default class {
                at = [1, 2];
                static test = 'fields at:vector2|vector2[]; in at; out value:vector2|vector2[]';
                execute({ at }) { return { value: at }; }
            }"#,
        )
        .unwrap();
    let mut graph = single("point");
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".into()];
    for (at, count) in [
        (json!([1, 2]), Value::Null),
        (json!([[1, 2], [3, 4]]), json!(2)),
    ] {
        graph.nodes[0].config = serde_json::from_value(json!({"at": at})).unwrap();
        live.update(&graph).unwrap();
        live.refresh(&ids).unwrap();
        let card = &look(&mut live, &ids, None).displays["n"];
        assert!(card["error"].is_null(), "{card}");
        assert!(card["counts"][0]["at"].is_null());
        assert_eq!(card["counts"][1]["value"], count);
    }
}

#[test]
fn fields_in_a_plate_row_leave_port_names_on_the_rails() {
    let mut engine = editor();
    engine
        .fixture(
            "area",
            r#"import {field, row, column, plate} from "@gemma/ui"; export default class {
              constructor(count = 7) { this.size = count; }
              width = 1;
              height = 2;
              left = 3;
              gain = 4;
              static test = 'args count:number; fields gain:number width:number height:number left:number; in gain width height left';
              display() { return plate(row(field("width"), column(field("height"), field("left", {label:"X"}), field("gain"), field("count")))); }
          }"#,
        ).unwrap();
    let mut live = engine.live(&single("area")).unwrap();
    let face = look(&mut live, &["n".into()], None).displays["n"]["card"]["face"].to_string();
    for (name, shown) in [
        ("Width", false),
        ("Height", false),
        ("X", true),
        ("Gain", false),
        ("Default", true),
    ] {
        assert_eq!(
            face.contains(&format!(r#""text":"{name}""#)),
            shown,
            "{name}"
        );
    }
}

#[test]
fn a_card_without_a_face_pulls_by_the_step_and_lists_what_an_address_names() {
    let mut engine = editor();
    engine
        .fixture(
            "plain",
            r#"
        export default class {
          share = 0.24;
          pause = 1;
          hears = "";
          plays = "";
          takes = "";
          static test = 'fields share:{"type":"number","unit":"%","step":0.1} pause:{"type":"number","unit":"s","step":0.5} hears:address(midi:) plays:{"type":"address","address":"midi:","save":true} takes:{"type":"address","address":".json,image/*","save":true}; in share pause hears plays takes';
      }"#,
        ).unwrap();
    let mut live = engine.live(&single("plain")).unwrap();
    let card = look(&mut live, &["n".into()], None).displays["n"].clone();
    let fields = &card["card"]["face"]["children"];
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

#[test]
fn replacing_the_toolkit_keeps_the_clock_plot_and_running_module() {
    let mut engine = editor();
    let toolkit = |heading: &str| {
        format!(
            "{}\nnumberProfiles.default = {{ ...numberProfiles.default, format: n => ({{ text: '{heading} ' + n }}) }};",
            embedded_ui()
        )
    };
    engine
        .fixture(
            "clock",
            r#"
        import {words} from "@gemma/ui";
        let executions = 0;
        export default class {
          static test = 'out n:number seconds:number';
          execute() { return {n:++executions,seconds:performance.now() / 1000}; }
          display(_, result) { const {n,seconds} = result ?? {}; return gp.text(words(5)).children([gp.text(n),gp.text(seconds)]); }
      }"#,
        ).unwrap();
    let mut live = engine.live(&single("clock")).unwrap();
    let ids = ["n".into()];
    live.install_ui(&toolkit("Original")).unwrap();
    for t in [0, 25, 50] {
        live.advance_to(Duration::from_millis(t), 32).unwrap();
        look(&mut live, &ids, None);
    }
    let before = look(&mut live, &ids, None);
    let original = &before.displays["n"];
    assert_eq!(original["card"]["root"]["text"], "Original 5", "{original}");
    assert_eq!(original["card"]["root"]["children"][1]["text"], "0.05");
    live.install_ui(&toolkit("Updated")).unwrap();
    assert!(live.install_ui("let x = ;").is_err());
    let after = look(&mut live, &ids, None);
    let changed = &after.displays["n"];
    assert_eq!(changed["card"]["root"]["text"], "Updated 5");
    assert_eq!(
        original["card"]["root"]["children"][0],
        changed["card"]["root"]["children"][0]
    );
    live.advance_to(Duration::from_millis(75), 32).unwrap();
    let next = look(&mut live, &ids, None);
    assert_ne!(
        next.displays["n"]["card"]["root"]["children"][0],
        changed["card"]["root"]["children"][0]
    );
}

#[test]
fn a_short_list_and_a_record_stay_the_same_objects_while_nothing_in_them_changes() {
    let mut engine = editor();
    let source = r#"
    import { memo } from "@gemma/core/internal.ts";
    let made = 0;
    const known = memo(() => ++made);
    export default class {
        static test = 'out now:number spot:record(x:number) few:number[]';
        execute() { return {now: performance.now(), spot: {x: 1}, few: [1, 2]}; }
        display(_, result) { const outputs = result ?? {}; return gp.text(outputs.now).child(gp.text(known(outputs.spot) + " and " + known(outputs.few))); }
    }"#;
    engine.fixture("still", source).unwrap();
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

#[test]
fn package_imports_in_validation_use_the_last_accepted_toolkit() {
    let source = r#"
        import { gp } from "@gemma/core";
        import { words } from "@gemma/ui";
        export default class { static test = ''; display() { return gp.text(words(5)).child(gp.text("direct")); } };
    "#;
    let mut live = editor().live(&Graph::default()).unwrap();
    let tag = "numberProfiles.default = { ...numberProfiles.default, format: () => ({ text: 'accepted' }) };";
    live.install_ui(&(embedded_ui().to_owned() + tag)).unwrap();
    live.fixture("tagged", source).unwrap();
    assert!(live.install_ui("numberProfiles.default = ;").is_err());
    let mut validation = live.validation(None).unwrap();
    validation.fixture("tagged", source).unwrap();
    let (_, preview) = validation.template("tagged", &[]).unwrap();
    assert_eq!(preview["card"]["root"]["text"], "accepted", "{preview}");
    assert_eq!(preview["card"]["root"]["children"][0]["text"], "direct");
    assert_eq!(preview, live.template("tagged", &[]).unwrap().1);
}

#[test]
fn toolkit_diagnostics_name_the_edited_file_and_prior_builders_still_work() {
    let mut engine = editor();
    engine
        .fixture(
            "custom",
            r#"
        import { words } from "@gemma/ui";
        const title = gp.text("Title");
        export default class { static test = ''; display() { return gp.row().child(title).child(gp.text(words(5))); } };
    "#,
        ).unwrap();
    let wrong = "export default class { n = 0; static test = 'fields n:number; in n'; display() { return gp.text(1).edit('n', { min: 3, max: 2 }); } };";
    engine.fixture("wrong", wrong).unwrap();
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
            "{}// @gemma-ui extra.ts\nnumberProfiles.default = {s}",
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
    assert_eq!(result["card"]["root"]["children"][0]["text"], "Title");
    assert_eq!(result["card"]["root"]["children"][1]["text"], "Updated");
}

#[test]
fn previews_preserve_media() {
    let mut engine = editor();
    engine
        .fixture(
            "media",
            r#"
        export default class {
            static test = 'out image:texture points:mesh(position:vector3)';
            execute() {
                const image = { width:1,height:1, data: new Uint8Array([255,0,0,255]) };
                return {image, points:{position:[1,2,3,4,5,6,7,8,9]}};
            }
            display(_, result) { const outputs = result ?? {};
                if (glance(outputs.image).data[3] !== 255 ||
                    outputs.points.position[2] !== 3)
                    throw Error("invalid data");
                return gp.image(outputs.image,{width:1,height:1});
            }
        }
    "#,
        )
        .unwrap();
    let listed = "export default class {
        static test = 'out image:texture';
        execute() { return { image: { width: 1, height: 1, data: new Uint8Array([255, 0, 0, 255]) } }; }
        display(_, result) { const {image} = result ?? {}; return gp.image(image,{width:1,height:1}); }
    }";
    engine.fixture("listed", listed).unwrap();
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
        let shown = &display["card"]["root"];
        assert!(shown["image"].is_object(), "{shown}");
    }
}

#[test]
fn records_that_only_resemble_a_drawing_or_a_picture_are_shown_as_data() {
    let mut engine = editor();
    let source = r#"
        import { canvas, plate } from "@gemma/ui";
        export default class {
            static test = 'out value:unknown';
            execute() { return { value: VALUE }; }
            display(_, result) { return plate(canvas(200, 100, p => p.show(result?.value, 0, 0, 200, 100))); }
        }"#;
    let mut nodes = json!({});
    for (kind, value) in [
        ("arrays", "{ layers: [new Float32Array(4)], density: 0.5 }"),
        ("names", "{ layers: [{ path: ['a', 'b'] }, { path: 'c' }] }"),
        ("empty", "{ layers: [], density: 0.5 }"),
        ("sheet", "{ width: 2, height: 3, data: 'abcdef' }"),
    ] {
        engine
            .fixture(kind, source.replace("VALUE", value))
            .unwrap();
        nodes[kind]["kind"] = kind.into();
    }
    let ids: Vec<String> = nodes.as_object().unwrap().keys().cloned().collect();
    let graph = serde_json::from_value(json!({ "nodes": nodes })).unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let preview =
        live.prepare_preview(&ids, None, false)(&mut gemma::Presenter::default()).unwrap();
    for (id, words) in [
        ("arrays", "layers 1 item, density 0.5"),
        ("names", "layers 2 items"),
        ("empty", "layers 0 items, density 0.5"),
        ("sheet", "width 2, height 3, data abcdef"),
    ] {
        let display = &preview.displays[id];
        assert_eq!(display["error"], Value::Null, "{id}");
        assert!(
            display["card"].to_string().contains(words),
            "{id}: {display}"
        );
    }
}

#[test]
fn large_media_reach_a_card_bit_for_bit_also_after_a_crash() {
    let mut engine = editor();
    let source = r#"
        const size = { width: 511, height: 257 }, area = size.width * size.height;
        const bytes = (n, seed) => Uint8Array.from({ length: n }, (_, i) => i * 167 + (i >> 8) * 13 + seed);
        const odd = [-0, 1e-45, 3.4028234e38, -1e-38, 0.1];
        const floats = (n, seed) => Float32Array.from({ length: n }, (_, i) => i % 7 ? i / 7 + seed : odd[i / 7 % 5]);
        const make = seed => ({
            color: { ...size, data: bytes(4 * area, seed).map((n, i) => i % 4 === 3 ? n | 1 : n) },
            gray: { ...size, data: bytes(area, seed + 1) },
            depth: { ...size, data: floats(area, seed) },
            solid: { position: floats(90000, seed), shade: floats(30000, seed + 1) },
            none: { position: [] },
        });
        const digest = (read, look = (value, key) => key ? value[key] : value.data) => [["color"], ["gray"], ["depth"], ["solid", "position"], ["solid", "shade"], ["none", "position"]]
            .map(([port, attribute]) => Bun.hash(look(read(port), attribute))).join();
        export default class {
            seed = 0;
            stop = "";
            static test = 'fields seed:number stop:string; in seed stop; out color:texture gray:texture depth:texture solid:mesh(position:vector3,shade:number) none:mesh(position:vector3) digest:string';
            EXECUTE({ seed, stop }) {
                if (stop === "simulation") process.exit(1);
                const media = make(seed);
                return { ...media, digest: digest(port => media[port]) };
            }
            display(config, result) { const outputs = result ?? {};
                if (config.stop === "display") process.exit(1);
                return gp.text(outputs.digest === digest(port => outputs[port], (media, attribute) => attribute ? media[attribute] : glance(media).data) ? "Same " + config.seed : "Different");
            }
        }"#;
    for (kind, execute) in [("direct", "execute"), ("threaded", "async execute")] {
        let source = source.replace("EXECUTE", execute);
        engine.fixture(kind, source).unwrap();
    }
    let graph = |seed: u32, stop: &str| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "a":{"kind":"direct","values":{"seed":seed,"stop":stop}},
            "b":{"kind":"threaded","values":{"seed":seed + 50}}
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

#[test]
fn waiting_pictures_in_a_list_keep_their_samples_apart() {
    let mut engine = editor();
    let source = r#"export default class {
        seed = 0;
        static test = 'fields seed:number; in seed; out list:{"type":"array","items":{"type":"texture"},"length":3}';
        execute({ seed }) { return { list: [0, 1, 2].map(i => ({ width: 1, height: 1, data: () => {
            if (i === 1) throw Error("torn");
            return new Uint8Array([seed, i, 7, 255]);
        } })) }; }
    }"#;
    engine.fixture("source", source).unwrap();
    for (kind, read) in [
        ("reads", "glance(image).data.join()"),
        ("sizes", "image.width"),
    ] {
        let card = format!(
            r#"export default class {{
                static test = 'in list:{{"type":"array","items":{{"type":"texture"}},"length":3}}';
                display(given) {{
                    const look = image => {{
                        try {{ return {read}; }}
                        catch (error) {{ return String(error).includes("torn") ? "torn" : "?"; }}
                    }};
                    return gp.text((given.list ?? []).map(look).join(" | "));
                }}
            }}"#
        );
        engine.fixture(kind, card).unwrap();
    }
    let graph = |seed: u32| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "s":{"kind":"source","values":{"seed":seed}},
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

#[test]
fn a_node_reads_what_comes_in_by_its_fields() {
    let mut engine = editor();
    let source = r#"export default class {
        static test = 'out image:texture mesh:mesh(position:vector3) places:record(position:vector3,name?:string)[]';
        execute() { return {
            image: { width: 2, height: 1, label: "image", data: () => Buffer.from([1, 2, 3, 4, 5, 6, 7, 8]) },
            mesh: { position: [0, 0, 0, 1, 0, 0, 0, 1, 0], label: "mesh" },
            places: { length: 2, position: [0, 0, 0, 5, 0, 0], name: ["a", null], label: { text: "places" } },
        }; }
    }"#;
    let reader = r#"export default class {
        static test = 'in image:texture mesh:mesh(position:vector3) places:points(position:vector3,name?:string); out read:unknown';
        execute({ image, mesh, places }) {
            const lists = { image: image.data, mesh: mesh.position, places: places.position }, once = image.data === lists.image;
            const read = [...Object.values(lists), places.name].map(list => [list.constructor.name, ...list]);
            return { read: [image.width, image.height, places.length, once, "data" in { ...image }, ...read] };
        }
        display(given) {
            let said = "";
            try { said += given.image.data; } catch (error) { said = error.message; }
            said += [given.image.label, given.mesh.label, given.places.label.text].join("-");
            return gp.text(said);
        }
    }"#;
    for (kind, code) in [("source", source), ("reader", reader)] {
        engine.fixture(kind, code).unwrap();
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

#[test]
fn a_picture_on_a_card_keeps_its_pixels_or_takes_their_mean_and_numbers_get_colors() {
    let source = r#"const color = [10,20,30,255, 200,100,50,128, 9,9,9,0, 0,0,0,255], gray = [0,7,128,255];
    const fourTimes = (pixels, wide) => [0, 1, 0, 1].flatMap(row => [0, 1, 0, 1].flatMap(column => pixels.slice(wide * (2 * row + column)).slice(0, wide)));
    export default class {
        read = false;
        static test = 'fields read:boolean; in read; out color:texture colors:texture gray:texture grays:texture number:texture vector:texture';
        execute() { return {
            color: { width: 2, height: 2, data: new Uint8Array(color) },
            colors: { width: 4, height: 4, data: new Uint8Array(fourTimes(color, 4)) },
            gray: { width: 2, height: 2, data: new Uint8Array(gray) },
            grays: { width: 4, height: 4, data: new Uint8Array(fourTimes(gray, 1)) },
            number: { width: 2, height: 1, data: new Float32Array([-1, 0.5]) },
            vector: { width: 2, height: 1, data: new Float32Array([0, 0, -3, 0]) },
        }; }
        display(config, result) { const outputs = result ?? {};
            const images = ["color", "colors", "gray", "grays", "number", "vector"].map(name => gp.image({ ...outputs[name] }, { width: 1, height: 1 }));
            const literal = config.read && glance(outputs.color).data.join() + " " + glance({ ...outputs.gray }).data.join() + " " + glance({ width: 1, height: 1, data: Float32Array.of(-3) }).data.join();
            return gp.div().children([...images, gp.text(literal)]);
        }
    }"#;
    let mut presenter = gemma::Presenter::default();
    for read in [false, true] {
        let mut engine = editor();
        engine.fixture("print", source).unwrap();
        let mut graph = single("print");
        graph.nodes[0].config.insert("read".into(), json!(read));
        let mut live = engine.live(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let frame = arrived(&mut live, &mut presenter, &["n".into()]);
        let shown = common::face(&frame, "n");
        assert_eq!(shown["error"], Value::Null, "{shown}");
        let literal = "10,20,30,255,200,100,50,128,9,9,9,0,0,0,0,255 0,7,128,255 -3";
        assert_eq!(shown.to_string().contains(literal), read, "{shown}");
        let children = &shown["card"]["root"]["children"];
        let images = children.as_array().unwrap().iter().filter_map(|child| {
            let part = &frame.parts[&child["image"].as_u64()?];
            let image: Value = serde_json::from_str(part.get()).unwrap();
            let bytes = &frame.prints[&image["pixels"].as_u64()?];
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

#[test]
fn a_glance_keeps_the_depths_and_directions_in_the_picture() {
    let mut engine = editor();
    engine.fixture("map", r#"export default class {
        static test = 'out depth:texture flow:texture';
        execute() {
            const width = 1281, height = 1;
            const depth = Float32Array.from({ length: width }, (_, i) => i % 2 ? 700 : 100000);
            const flow = Float32Array.from({ length: 2 * width }, (_, i) => [1, -2, -3, 4][i % 4]);
            return { depth: { width, height, data: depth }, flow: { width, height, data: flow } };
        }
        display(_, result) {
            if (!result) return gp.div();
            const { depth, flow } = result;
            const face = gp.image(depth, { width: 256, height: 1 });
            const a = glance(depth), b = glance(flow);
            const ok = a && b && a.width < depth.width && b.width < flow.width &&
                a.data.includes(700) && a.data.includes(100000) && a.data.every(n => n === 700 || n === 100000) &&
                b.data.every((x, i, v) => i % 2 || x === 1 && v[i + 1] === -2 || x === -3 && v[i + 1] === 4);
            return gp.div().children([face, gp.text(ok ? "original values" : "invented values")]);
        }
    }"#).unwrap();
    let mut live = engine.live(&single("map")).unwrap();
    live.step().unwrap();
    let frame = arrived(&mut live, &mut gemma::Presenter::default(), &["n".into()]);
    let shown = common::face(&frame, "n");
    assert!(shown.to_string().contains("original values"), "{shown}");
}

#[test]
fn fine_lines_on_a_card_keep_their_coverage_as_the_view_changes() {
    let mut engine = editor();
    engine.fixture("lines", r#"export default class {
        static test = 'out image:texture';
        execute() {
            const data = Uint8Array.from({length: 15 * 3 * 4}, (_, i) =>
                i % 4 === 3 || [0, 6, 14].includes(Math.floor(i / 4) % 15) ? 255 : 0);
            return { image: { width: 15, height: 3, data } };
        }
        display(_, result) { return result ? gp.image(result.image, { width: 3, height: 1 }) : gp.div(); }
    }"#).unwrap();
    let mut live = engine.live(&single("lines")).unwrap();
    live.step().unwrap();
    let mut painter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut draw = |density| {
        let view = gemma::PreviewView {
            density: Some(density),
            ..Default::default()
        };
        let frame = live.prepare_changes(["n".into()].into(), None, false, view, basis.ticket())(
            &mut painter,
        )
        .unwrap();
        assert!(basis.update(frame.basis));
        frame
            .prints
            .iter()
            .next()
            .unwrap()
            .1
            .iter()
            .step_by(4)
            .copied()
            .collect::<Vec<_>>()
    };
    assert_eq!(draw(1.), [124; 3]);
    assert_eq!(draw(2.), [170, 0, 170, 0, 0, 170].repeat(2));
    assert_eq!(
        draw(6.),
        [255, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 255].repeat(3)
    );
}

#[test]
fn a_new_picture_comes_with_its_pixels_beside_the_same_old_one() {
    let mut engine = editor();
    let source = r#"export default class {
            level = 1;
            static test = 'fields level:number; in level still?:texture; out image:texture';
            execute({ level }) { return { image: { width: 1, height: 1, data: new Uint8Array([level, level, level, 255]) } }; }
            display({ level, still }, result) { const { image } = result ?? {}; return gp.div().children([still, level < 2 ? still : image, ...level ? [] : [still]].flatMap(one => one ? [gp.image({ ...one }, { width: 1, height: 1 })] : [])); }
        }"#;
    engine.fixture("pair", source).unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes": {
        "n": {"kind": "pair", "inputs": {"still": "still.image"}},
        "still": {"kind": "pair"},
    }}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let mut presenter = gemma::Presenter::default();
    for level in 0..4 {
        let node = graph.nodes.iter_mut().find(|node| node.id == "n");
        node.unwrap().config.insert("level".into(), json!(level));
        live.update(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let frame = arrived(&mut live, &mut presenter, &["n".into()]);
        let shown = common::face(&frame, "n");
        let image = &shown["card"]["root"]["children"][1]["image"];
        let part = image.as_u64().map(|part| frame.parts[&part].get());
        let image = part.map_or(image.clone(), |part| serde_json::from_str(part).unwrap());
        let pixels = image["pixels"].as_u64().unwrap();
        assert_eq!(frame.prints[&pixels][0], [1, level][usize::from(level > 1)]);
    }
}

#[test]
fn a_still_card_finishes_the_last_picture_after_edits_and_reload() {
    let mut engine = editor();
    let source = r#"export default class {
        level = 1;
        offset = [0, 0];
        preview;
        static test = 'fields level:number offset:vector2; in level; out light:number';
        execute({ level }) { return { light: level + (this.preview ?? this.offset)[0] }; }
        display(_, { light }) {
            let waiting = true;
            return gp.image({ width: 1, height: 1, data() {
                if (waiting) { waiting = false; throw { passing: "late" }; }
                return Uint8Array.of(light, light, light, 255);
            } }, { width: 1, height: 1 }).onDrag(({ dx, held }) => {
                this.preview = held ? [dx, 0] : undefined;
                return { level: dx };
            });
        }
    }"#;
    engine.fixture("still", source).unwrap();
    engine
        .fixture(
            "revised",
            source.replace("light: level", "light: level + 1"),
        )
        .unwrap();
    let mut graph = single("still");
    let mut live = engine.live(&graph).unwrap();
    let ids = Arc::<[String]>::from(["n".into()]);
    let mut painter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut draw = |live: &mut gemma::LiveGraph| {
        let view = Default::default();
        let next = live.prepare_changes(ids.clone(), None, false, view, basis.ticket());
        let frame = next(&mut painter).unwrap();
        assert!(basis.update(frame.basis.clone()));
        frame
    };
    let mut drag = String::new();
    for (kind, movement, expected) in [
        ("still", None, Some(1)),
        ("still", Some((2, true)), None),
        ("still", Some((3, false)), Some(3)),
        ("revised", None, Some(4)),
    ] {
        graph.nodes[0].kind = kind.into();
        if let Some((dx, held)) = movement {
            let event = json!({"gesture":"drag","dx":dx,"begin":held,"held":held});
            let edits = live.ui_action("n", &drag, &event).unwrap();
            graph.nodes[0].config.extend(edits.values);
        }
        live.update(&graph).unwrap();
        live.refresh_at(&ids, Duration::ZERO).unwrap();
        assert!(draw(&mut live).late);
        let Some(expected) = expected else { continue };
        let mut frames = std::iter::repeat_with(|| draw(&mut live)).take(3);
        let frame = frames.find(|frame| !frame.late).unwrap();
        assert!(frame.displays.contains_key("n"), "missing level {expected}");
        let shown = common::face(&frame, "n");
        drag = shown["card"]["root"]["drag"]["name"]
            .as_str()
            .unwrap()
            .to_owned();
        let image = &shown["card"]["root"]["image"];
        let part = image.as_u64().map(|part| frame.parts[&part].get());
        let image = part.map_or(image.clone(), |part| serde_json::from_str(part).unwrap());
        let pixels = image["pixels"].as_u64().unwrap();
        assert_eq!(frame.prints[&pixels][0], expected);
        let idle = draw(&mut live);
        assert!(!idle.late && idle.displays.is_empty());
    }
}

#[test]
fn a_card_keeps_the_error_until_the_picture_is_replaced() {
    let mut engine = editor();
    let source = r#"let tries = 0;
        export default class {
            static test = 'out image:texture';
            execute() { return { image: { width: 1, height: 1, data: () => {
                if (!tries++) throw Error("out of ink");
                return new Uint8Array([1, 2, 3, 255]);
            } } }; }
            display(_, result) { const {image} = result ?? {}; try { return gp.text(glance(image).data.join()); } catch (error) { return gp.text(error.message); } }
        }"#;
    engine.fixture("ink", source).unwrap();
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

#[test]
fn a_face_that_read_something_gets_it_at_once_from_then_on() {
    let mesh = "mesh(x:number)";
    let picture = "{ width: 1, height: 1, data: new Uint8Array([n, 0, 0, 255]) }";
    for (port, given, read) in [
        ("texture", picture, "glance(outputs.port)?.data[0]"),
        (
            mesh,
            "{ position: Array(9).fill(0), x: [n, n, n] }",
            "outputs.port.x[0]",
        ),
    ] {
        let mut engine = editor();
        let source = format!(
            "let runs = 0;
            export default class {{
                n = 0;
                static test = 'fields n:number; in n; out port:{port}';
                execute({{ n }}) {{ return {{ port: {given} }}; }}
                display(_, result) {{ const outputs = result ?? {{}}; runs++; return gp.text({read} + ' in run ' + runs); }}
            }}"
        );
        engine.fixture("n", source).unwrap();
        let graph = |n: u32| -> Graph {
            serde_json::from_value(json!({"nodes":{"n":{"kind":"n","values":{"n":n}}}})).unwrap()
        };
        let mut live = engine.live(&graph(0)).unwrap();
        let mut presenter = gemma::Presenter::default();
        for (n, run) in [(1, 1), (2, 2), (3, 3)] {
            live.update(&graph(n)).unwrap();
            live.step().unwrap();
            let frame = arrived(&mut live, &mut presenter, &["n".into()]);
            let shown = common::face(&frame, "n").to_string();
            assert!(shown.contains(&format!("\"{n} in run {run}\"")), "{shown}");
        }
    }
}

#[test]
fn a_mesh_that_no_face_reads_is_not_worked_out() {
    let mut engine = editor();
    let source = "export default class {
        static test = 'out mesh:mesh(x:number)';
        execute() { return { mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: { type: 'number' } }, () => { throw Error('worked out'); }, 7) }; }
        display(_, result) { const outputs = result ?? {}; return gp.text(Object.keys(outputs.mesh).includes('x') ? 'unread' : 'missing' ); }
    }";
    engine.fixture("n", source).unwrap();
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

#[test]
fn a_failed_thumbnail_stays_on_the_face_and_leaves_the_mesh_unread() {
    let mut engine = editor();
    let source = r#"
        import { canvas, plate, readout } from "@gemma/ui";
        const { lateMesh } = globalThis[Symbol.for("gemma.media")], columns = { position: { type: 'vector', items: { type: 'number' }, length: 3 } };
        export default class {
            static test = 'out shape:mesh(position:vector3) n:number';
            execute() {
                const shape = lateMesh(columns, () => { throw "Read triangles"; }, 3, {
                    preview() { throw "Picture broke"; },
                });
                return { shape, n: 7 };
            }
            display(_, result) { const { shape } = result ?? {};
                return plate(canvas(200, 80, p => p.show(shape, 0, 0, 200, 80)), readout("Thumbnail"));
            }
        }"#;
    engine.fixture("n", source).unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    let ids = ["n".into()];
    let mut presenter = gemma::Presenter::default();
    for _ in 0..2 {
        live.refresh(&ids).unwrap();
        let frame = arrived(&mut live, &mut presenter, &ids);
        let mut card = common::face(&frame, "n");
        complete(&mut card, &frame);
        let text = card.to_string();
        assert!(text.contains("Picture broke"), "{text}");
        assert!(card["error"].is_null() && card["media_error"].is_null());
        assert_eq!(frame.errors["n"], "Picture broke");
        assert!(live.errors().is_empty());
        assert_eq!(live.results()["n"]["n"], 7);
    }
}

#[test]
fn a_face_takes_places_that_are_still_on_the_graphics_card() {
    if !common::graphics() {
        return;
    }
    let mut engine = editor();
    let source = "
        import { computeColumns } from 'ROOT/libraries/graphics/pass.ts';
        import { withoutGaps } from 'ROOT/libraries/scene/places.ts';
        const code = `@group(0) @binding(1) var<storage, read_write> position: array<f32>;
            @compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id: vec3u) { position[id.x] = 1; }`;
        export default class {
            static test = 'out places:points(position:vector3)';
            execute() { return { places: { length: 3, ...computeColumns({ code, groups: 1, columns: { position: 9 } }) } }; }
            display(_, result) { const outputs = result ?? {}; return gp.text(withoutGaps(outputs.places).length + ' places'); }
        };";
    let source = source.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("n", source).unwrap();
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

#[test]
fn a_list_that_stays_is_searched_for_waiting_pictures_only_once() {
    let mut engine = editor();
    for (kind, source) in [
        (
            "list",
            r#"globalThis.tries = 0;
            const make = draw => ({ width: 1, height: 1, data: draw });
            export default class {
                static test = 'out list:texture[]';
                execute() { return { list: [make(() => new Uint8Array([1, 2, 3, 4])), make(() => { tries++; throw Error("torn"); })] }; }
            }"#,
        ),
        (
            "card",
            r#"export default class {
                at = 0;
                n = 0;
                static test = 'fields at:number n:number; in at list:texture[] n; out tries:number';
                execute() { performance.now(); return { tries }; }
                display(given) { return gp.text(glance(given.list[given.at]).data.join()); }
            }"#,
        ),
        ("number", &common::library_node("relay")),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let graph = |value: i32| -> Graph {
        serde_json::from_value(json!({"nodes":{
            "list":{"kind":"list"},
            "good":{"kind":"card","inputs":{"list":"list.list"}},
            "torn":{"kind":"card","inputs":{"n":"number.value","list":"list.list"},"values":{"at":1}},
            "number":{"kind":"number","values":{"value":value}}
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

#[test]
fn a_picture_that_never_gets_done_switches_off_its_node_and_no_other() {
    let mut scripts = gemma::Scripts::embedded();
    scripts
        .engine
        .get_mut("bun")
        .unwrap()
        .push_str("\nglobalThis.limitPictures = () => { watch.budget = 100; };");
    let mut engine = Engine::in_project_with_scripts(
        ".".as_ref(),
        gemma::embedded_prelude(),
        Some(LONG),
        embedded_ui(),
        scripts.into(),
        None,
    )
    .unwrap();
    let ink = r#"export default class {
        slow = true;
        static test = 'fields slow:boolean; in slow; out image:texture';
        execute({ slow }) {
            const tick = Math.round(performance.now());
            return { image: { width: 1, height: 1, data: () => {
                while (slow) Bun.sleepSync(1);
                return new Uint8Array([tick, 2, 3, 4]);
            } } };
        }
    }"#;
    let view = r#"export default class {
        static test = 'in image:texture';
        display(given) { return gp.text(given.image ? glance(given.image).data.join() : "none"); }
    }"#;
    let sum = r#"export default class {
        static test = 'in image:texture; out sum:number';
        execute({ image }) { return { sum: image && image.data.reduce((sum, n) => sum + n) }; }
    }"#;
    let kinds = [("ink", ink), ("view", view), ("sum", sum)];
    for (kind, source) in kinds {
        engine.fixture(kind, source).unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({
        "ticks":1000,
        "nodes":{
            "ink":{"kind":"ink"},
            "fine":{"kind":"ink","values":{"slow":false}},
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
    export default class {
        static test = 'out n:number';
        execute() { return { n: 7 }; }
        display() {
            glance({ width: 1, height: 1, data: () => { while (true) Bun.sleepSync(1); } });
            return gp.div();
        }
    }"#;
    live.fixture_at("sketch", sketch, None).unwrap();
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
    until(|| {
        let frame = look(&mut live, &["sketch".into()], None);
        let error = frame.displays.get("sketch").map(|face| &face["error"]);
        error.is_some_and(|error| error.to_string().contains("It is drawn again"))
    });
    live.refresh(&["sketch".into()]).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["sketch"]["n"], 7);
}

fn complete(value: &mut Value, frame: &gemma::PreviewFrame) {
    let fill = |value: &mut Value| {
        if let Some(number) = value.as_u64() {
            *value = serde_json::from_str(frame.parts[&number].get()).unwrap();
        }
    };
    if let Some(pixels) = value.get_mut("pixels") {
        if let Some(number) = pixels.as_u64() {
            let print = &frame.prints[&number];
            assert_eq!([print[0], print[1], print[3]], [0, 0, 255]);
        }
        *pixels = Value::Null;
    }
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value) {
                    ("commands", Value::Array(commands)) => commands.iter_mut().for_each(fill),
                    ("children", Value::Array(children)) => {
                        for child in children {
                            fill(child);
                            complete(child, frame);
                        }
                    }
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

#[test]
fn tempo_shows_the_clock_between_steps_without_consuming_the_beat() {
    let mut engine = editor();
    engine
        .fixture("tempo", common::library_node("tempo"))
        .unwrap();
    let graph = common::every_ms(json!({
        "t":{"kind":"tempo","values":{"source":"MIDI In","receive":"midi:Desk"}}
    }));
    let mut live = engine.live(&graph).unwrap();
    live.perform(true).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let ids = Arc::<[String]>::from(["t".into()]);
    let mut painter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut draw = |live: &mut gemma::LiveGraph| {
        until(|| {
            let frame =
                live.prepare_changes(ids.clone(), None, false, Default::default(), basis.ticket())(
                    &mut painter,
                )
                .unwrap();
            assert!(basis.update(frame.basis.clone()));
            if frame.late { Err("late") } else { Ok(frame) }
        })
    };
    draw(&mut live);
    assert!(draw(&mut live).displays.is_empty());
    let event = |value, fault| gemma::devices::News("clock:Desk".into(), value, fault);
    live.touch(&[event(Value::Null, Some("unplugged".into()))])
        .unwrap();
    assert_eq!(draw(&mut live).errors["t"], "unplugged");
    let start = json!({"state":"Playing","beats":1.,"duration":0.5,
        "events":[{"kind":"Beat","pulse":true,"at":0.001,"beats":1.}]});
    live.touch(&[event(start, None)]).unwrap();
    let frame = draw(&mut live);
    assert!(frame.errors.is_empty());
    let mut face = serde_json::from_str(frame.displays["t"].get()).unwrap();
    complete(&mut face, &frame);
    assert!(face.to_string().contains("Playing"));
    for ms in [1, 2] {
        let at = Duration::from_millis(ms);
        live.advance_to(at, 1).unwrap();
        live.refresh_at(&ids, at).unwrap();
        assert_eq!(live.results()["t"]["pulses"], u8::from(ms == 1));
    }
}

#[test]
fn frames_that_carry_only_changes_add_up_to_complete_ones() {
    let mut engine = editor();
    engine
        .fixture(
            "gauge",
            r##"export default class {
                rate = 1;
                die = false;
                quit = false;
                on = false;
                static test = 'fields rate:number die:boolean quit:boolean on:boolean; in rate die quit on; out level:number picture:texture note:string rows:unknown page:string';
                level = 0;
                execute({ die, rate }) { performance.now();
                    if (die) process.exit(1);
                    const level = this.level += rate;
                    const shade = Math.floor(level / 3) * 20 % 240;
                    const rows = Array.from({length:90}, (_, i) => ({i, turn:Math.floor(level / 4), gap:null}));
                    return {level, note:"\0" + shade, rows, page:"\0".repeat(5000) + Math.floor(level / 5),
                        picture:{ width:1,height:1, data: new Uint8Array([shade,0,0,255]) }};
                }
                display(config, result) { const outputs = result ?? {};
                    if (config.quit) process.exit(1);
                    const level = outputs.level ?? 0, picture = outputs.picture;
                    const canvas = gp.canvas(({draw}) => {
                        for (let x = 0; x < 40; x += 2) draw.rect(x, 0, 1, 20, {fill:"#101010"});
                        draw.path(`M20 20L${level} 0`, {stroke:"#ffffff"});
                    }, {width:40, height:20});
                    return gp.row().children([
                        gp.div().size(40,20).bg(config.on ? "#303030" : "#202020").child(canvas),
                        picture ? gp.image(picture, {width:4, height:4}) : gp.div().size(4),
                        gp.text((picture && glance(picture).data[0]) + outputs.note),
                        gp.text(outputs.rows?.[89].turn + "/" + outputs.page?.slice(5000)),
                        gp.text(level),
                    ]);
                }
            }"##,
        ).unwrap();
    let face = "export default class { static test = ''; display() { return gp.text(String(performance.now())); } }";
    engine.fixture("face", face).unwrap();
    let lever = "export default class {
        on = false;
        static test = 'fields on:boolean; in on; out on:boolean';
        execute(row) { return row; }
        display(config) { return gp.text(String(config.on)); }
    }";
    engine.fixture("lever", lever).unwrap();
    let mut graph = common::graph(json!({
        "gauge":{"kind":"gauge","inputs":{"on":"lever.on"}},
        "twin":{"kind":"gauge"},
        "lever":{"kind":"lever"}
    }));
    let mut live = engine.live(&graph).unwrap();
    let mut whole = gemma::Presenter::default();
    let mut steady = gemma::Presenter::default();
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
            continue;
        }
        let (expected, actual) = (expected.unwrap(), actual.unwrap());
        assert_eq!(actual.errors, expected.errors);
        assert_eq!(actual.sample, expected.sample);
        assert_eq!(actual.shows_clock, faces.contains(&frame), "{frame}");
        assert_eq!(actual.animate || actual.shows_clock, expected.animate);
        assert_eq!(*actual.flowing, expected.flowing);
        if actual.late {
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
    }
}

#[test]
fn a_face_outlives_the_card_it_shared_parts_with_and_follows_an_object_that_changes() {
    let mut engine = editor();
    let source = r##"
        import { plate } from "@gemma/ui";
        const paint = gp.linear("#101010", "#e0e0e0");
        export default class {
            label = "";
            bare = false;
            angle = 0;
            static test = 'fields label:string bare:boolean angle:number; in label bare angle';
            display({ label, bare, angle }) {
                paint.angle = angle;
                const face = gp.div().size(40).bg(paint).child(gp.text(label));
                return bare ? face : plate(face);
            }
        };"##;
    engine.fixture("face", source).unwrap();
    let mut graph = single("face");
    let mut live = engine.live(&graph).unwrap();
    let mut steady = gemma::Presenter::default();
    for (cards, label, bare, angle) in [
        (1, "one", true, 0),
        (1, "one", false, 0),
        (2, "one", false, 90),
        (1, "one", false, 90),
        (1, "two", false, 90),
        (1, "two", false, 45),
    ] {
        graph.nodes.truncate(cards);
        if graph.nodes.len() < cards {
            graph.nodes.push(Node::new("twin", "face"));
        }
        for node in &mut graph.nodes {
            let config = json!({"label": label, "bare": bare, "angle": angle});
            node.config = serde_json::from_value(config).unwrap();
        }
        live.update(&graph).unwrap();
        let ids: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        let frame = arrived(&mut live, &mut steady, &ids);
        let whole = look(&mut live, &ids, None);
        for id in &ids {
            let mut display = serde_json::from_str(frame.displays[id].get()).unwrap();
            complete(&mut display, &frame);
            assert_eq!(display, json!(whole.displays[id]), "{label} {angle}");
            assert!(
                display.to_string().contains(&format!("\"angle\":{angle}")),
                "{display}"
            );
        }
    }
}

#[test]
fn a_painter_that_starts_again_can_press_the_control() {
    let mut engine = editor();
    let source = "export default class {
        n = 1;
        static test = 'fields n:number; in n';
        display({ n }) { return gp.text(n).onPress({ n: n + 1 }); }
    }";
    engine.fixture("key", source).unwrap();
    let mut live = engine.live(&single("key")).unwrap();
    let ids = ["n".to_owned()];
    arrived(&mut live, &mut gemma::Presenter::default(), &ids);
    live.leave(ids.clone());
    let mut again = gemma::Presenter::default();
    let frame = arrived(&mut live, &mut again, &ids);
    let mut face = serde_json::from_str(frame.displays["n"].get()).unwrap();
    complete(&mut face, &frame);
    let press = crate::hand::controls(&face, "press")[0].0;
    let deed = live.ui_action("n", press, &json!({"gesture": "press", "begin": true}));
    assert_eq!(deed.unwrap().values["n"], 2);
}

#[tokio::test]
async fn changed_scrolls_both_edges_even_when_no_frame_saw_the_pulse() {
    scrolls_both_edges("changed", "value", 0.046).await;
}

#[tokio::test]
async fn turns_on_scrolls_both_edges_even_when_no_frame_saw_the_pulse() {
    scrolls_both_edges("turns-on", "trigger", 0.041).await;
}

async fn scrolls_both_edges(detector: &str, input: &str, step: f64) {
    let mut engine = editor();
    common::with_defaults(&mut engine, detector, json!({(input): false}));
    let mut graph = single(detector);
    graph.nodes[0].config.insert("hold".into(), json!(0.75));
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::from_millis(999), 1000).unwrap();
    graph.nodes[0].config.insert(input.into(), json!(true));
    let paths = regex::Regex::new(r#""d":"(M[^"]+)""#).unwrap();
    let edge = regex::Regex::new(r"H([\d.]+)V").unwrap();
    let arrow = regex::Regex::new(r"M([\d.]+) [\d.]+h10l-5").unwrap();
    for (ms, hold) in [(2000, 0.75), (2500, 0.25), (6000, 0.25)] {
        graph.nodes[0].config.insert("hold".into(), json!(hold));
        live.update(&graph).unwrap();
        let at = Duration::from_millis(ms);
        assert!(live.advance_to(at, 1000).unwrap().reached);
        let display = &look(&mut live, &["n".into()], None).displays["n"];
        assert!(display["error"].is_null(), "{display}");
        let data = display.to_string();
        let mut edges = Vec::new();
        for path in paths.captures_iter(&data) {
            let xs: Vec<_> = edge
                .captures_iter(&path[1])
                .map(|point| point[1].parse::<f64>().unwrap())
                .collect();
            if !xs.is_empty() && edges.last() != Some(&xs) {
                edges.push(xs);
            }
        }
        let arrows: Vec<_> = arrow
            .captures_iter(&data)
            .map(|mark| mark[1].parse::<f64>().unwrap() + 5.)
            .collect();
        if ms == 6000 {
            assert!(edges.is_empty() && arrows.is_empty());
            continue;
        }
        let [start, end] = [1000, 1750].map(|at| 198. - (ms - at) as f64 * step);
        assert_eq!(edges, [vec![start], vec![start, end]]);
        let marked = detector == "turns-on";
        assert_eq!(arrows, if marked { vec![start] } else { vec![] });
    }
}

#[test]
fn two_movements_of_one_name_stay_apart() {
    let mut engine = editor();
    let source = "import {travel} from '@gemma/ui'; export default class { static test = '';
        display() { return gp.row().children([3, 0].map(place => gp.text(travel('sink', place)))); }
    }";
    engine.fixture("moves", source).unwrap();
    let mut live = engine.live(&single("moves")).unwrap();
    let mut presenter = gemma::Presenter {
        motion: true,
        ..Default::default()
    };
    let show = live.prepare_preview(&["n".into()], None, false);
    let shown = show(&mut presenter).unwrap();
    let parts = &shown.displays["n"]["card"]["root"]["children"];
    assert_eq!(
        [0, 1].map(|i| parts[i]["text"].as_str().unwrap()),
        ["3", "0"]
    );
}

#[test]
fn a_press_uses_the_memory_of_the_display_that_offered_it() {
    let mut engine = editor();
    engine
        .fixture(
            "memory",
            r#"
        import { canvas } from "@gemma/ui";
        export default class {
          n = 0;
          static test = 'fields n:number; in n';
          execute({ n }) { this.stored = n + 42; return {}; }
          display() {
            const stored = this.stored;
            return canvas(96, 28, p => p.show("Restore", 0, 0, 96, 28, {
              fill: "key", onPress: () => ({ n: stored }),
            }));
          }
      };"#,
        )
        .unwrap();
    let mut hand = Hand::new(engine, single("memory"));
    let frame = arrived(
        &mut hand.live,
        &mut gemma::Presenter::default(),
        &["n".into()],
    );
    let mut face = serde_json::from_str(frame.displays["n"].get()).unwrap();
    complete(&mut face, &frame);
    let press = crate::hand::controls(&face, "press")[0].0;
    hand.set(json!({"n": 7}));
    hand.act(press, json!({}));
    assert_eq!(hand.saved("n"), 42);
    let next = &hand.grips("press")[0].0;
    hand.act(next, json!({}));
    assert_eq!(hand.saved("n"), 84);
}

#[test]
fn a_press_finds_the_face_as_the_one_before_left_it_and_a_pull_keeps_the_first() {
    let mut engine = editor();
    engine
        .fixture(
            "hand",
            r#"
        export default class {
          size = 20;
          static test = 'fields size:number bars:number[]; in size bars*?:number';
          bars = [];
          display({ size, bars }) { return gp.div().children([
            gp.div().id("more").onPress({ size: size + 1 }),
            gp.div().id("wide").onDrag(({ dx }) => ({ size: size + dx })),
            gp.div().id("bar").onPress({ bars: size }),
            ...bars.map((_, i) => gp.div().id("bars" + i).onPress({ ["bars" + i]: undefined })),
          ]); }
      };"#,
        )
        .unwrap();
    let mut hand = Hand::new(engine, single("hand"));
    for size in [21, 22, 23] {
        let press = &hand.grips("press")[0].0;
        hand.act(press, json!({}));
        assert_eq!(hand.saved("size"), size);
    }
    let wide = &hand.grips("drag")[0].0;
    hand.drag(wide, [0., 0.], &[[5., 0.], [10., 0.]]);
    assert_eq!(hand.saved("size"), 33);
    for name in ["bars0", "bars1"] {
        let bar = &hand.grips("press")[1].0;
        hand.act(bar, json!({}));
        assert_eq!(hand.saved(name), 33);
    }
    let first = &hand.grips("press")[2].0;
    hand.act(first, json!({}));
    assert!(hand.saved("bars0").is_null());
}

#[test]
fn a_card_edits_fields_and_resets_them_without_saving_mouse_state() {
    let mut engine = editor();
    engine
        .fixture(
            "local",
            r#"
        import { field, plate } from "@gemma/ui";
        export default class {
          distance = 3;
          presses = 0;
          way = "Up";
          static test = 'fields distance:number(0,20) way:{"type":"choice","union":[{"type":"literal","literal":"Up"},{"type":"literal","literal":"Down"}]}; out result:number';
          execute() { return { result: this.distance + this.presses }; }
          display() { return plate(
            gp.div().id("press").size(80, 20).onPress(() => {
              this.presses++;
              return this.way === "Up" ? { way: "Down" } : { way: undefined, distance: undefined };
            }),
            field("distance"), field("way")
          ); }
        }"#,
        ).unwrap();
    let mut hand = Hand::new(engine, single("local"));
    assert!(hand.live.interfaces()["n"].inputs.is_empty());
    hand.act(
        "$gemma.edit",
        json!({"gesture":"type","begin":true,"binding":"distance","path":"","rules":{},"text":"9"}),
    );
    assert_eq!(hand.saved("distance"), 9);
    for (way, expected) in [(json!("Down"), 10), (Value::Null, 5)] {
        let press = &hand.grips("press")[0].0;
        hand.act(press, json!({}));
        assert_eq!(hand.saved("way"), &way);
        assert!(hand.saved("presses").is_null());
        assert_eq!(hand.output("result"), &json!(expected));
    }
    assert!(hand.saved("distance").is_null());
}

#[test]
fn an_input_that_only_the_card_reads_runs_nothing() {
    let mut engine = editor();
    let source = r#"
        let runs = 0;
        export default class {
            size = 2;
            angle = 10;
            static test = 'fields size:number angle:number; in size angle; out runs:number';
            execute({ size }) { return { runs: size && ++runs }; }
            display(config, result) { const outputs = result ?? {}; return gp.text(`${config.size} at ${config.angle}, run ${outputs.runs}`); }
        }"#;
    engine.fixture("solid", source).unwrap();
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
    set(&mut live, "angle", 22);
    set(&mut live, "size", 3);
    shows(&mut live, "3 at 22, run 2");
}

#[test]
fn the_first_control_of_an_input_decides_the_row_of_a_group() {
    let mut engine = editor();
    let source = r#"import { field, knob, row } from "@gemma/ui"; export default class {
        a = 1;
        b = 1;
        c = 1;
        static test = 'fields a:number b:number c:number; in a b c';
        display() { return row(knob("a"), field("a", { step: 5 }), field("b", { step: 5 }), field("c", { step: 5 }).id("other")); }
    }"#;
    engine.fixture_at("dials", source, None).unwrap();
    let mut graph = single("dials");
    let inputs = ["a", "b", "c"].map(String::from);
    let end = |node: &str, port: &String| gemma::Endpoint {
        node: node.into(),
        port: port.clone(),
    };
    let wires = inputs.iter();
    let wires = wires.map(|port| gemma::Connection::new(end("g/in", port), end("n", port)));
    graph.connections.extend(wires);
    graph.groups.push(gemma::NodeGroup {
        paper: 0,
        independent: false,
        identity: None,
        origin: None,
        variants: None,
        id: "g".into(),
        name: "g".into(),
        members: vec!["n".into()],
        inputs: inputs.into(),
        outputs: vec![],
    });
    let mut live = engine.live(&graph).unwrap();
    let display = &look(&mut live, &["n".into()], None).displays["n"];
    let rules = |i: usize| &display["lines"][i]["surface"]["root"]["edit"]["rules"];
    assert_eq!(
        [0, 1, 2].map(rules),
        [&json!({}), &json!({"step": 5}), &json!({})]
    );
}

#[test]
fn only_a_key_that_a_card_draws_is_a_key_in_the_row_of_a_group() {
    let node = |own: &str| {
        format!(
            r#"import {{ runKey }} from "@gemma/core/internal.ts"; import {{ field, plate }} from "@gemma/ui"; export default class {{
            startPressed = false;
            start = false;
            static test = 'fields startPressed:boolean start:boolean; in startPressed start';
            display() {{ return plate({own}); }}
        }}"#
        )
    };
    for (own, key) in [
        ("runKey('start', false, 248)", true),
        ("field('start')", false),
    ] {
        let mut engine = editor();
        engine.fixture_at("run", &node(own), None).unwrap();
        let mut graph = single("run");
        let end = |node: &str| gemma::Endpoint {
            node: node.into(),
            port: "start".into(),
        };
        let wire = gemma::Connection::new(end("g/in"), end("n"));
        graph.connections.push(wire);
        graph.groups.push(gemma::NodeGroup {
            paper: 0,
            independent: false,
            identity: None,
            origin: None,
            variants: None,
            id: "g".into(),
            name: "g".into(),
            members: vec!["n".into()],
            inputs: vec!["start".into()],
            outputs: vec![],
        });
        let mut live = engine.live(&graph).unwrap();
        let display = &look(&mut live, &["n".into()], None).displays["n"];
        let row = &display["lines"][0]["surface"]["root"];
        assert_eq!(row["drag"].is_object(), key, "{own}: {row}");
    }
}

#[test]
fn a_node_hands_its_group_the_values_it_makes_and_the_key_it_waits_for() {
    let mut engine = editor();
    let source = r#"import { wish } from "@gemma/core/internal.ts"; import { canvas, plate } from "@gemma/ui"; export default class {
        static test = 'out count:number image:texture';
        execute() { return { count: 1, image: { width: 2, height: 1, data: new Uint8Array(8) } }; }
        display() {
            const key = () => canvas(80, 30, p => p.show("Get", 0, 0, 80, 30, { fill: "key", onPress: {} }));
            wish(80, 30, key, true);
            return plate(key());
        }
    }"#;
    engine.fixture_at("maker", source, None).unwrap();
    let mut graph = single("maker");
    let end = |node: &str, port: &str| gemma::Endpoint {
        node: node.into(),
        port: port.into(),
    };
    let outputs = ["count", "image"];
    let wires = outputs.map(|port| gemma::Connection::new(end("n", port), end("g/out", port)));
    graph.connections.extend(wires);
    graph.groups.push(gemma::NodeGroup {
        paper: 0,
        independent: false,
        identity: None,
        origin: None,
        variants: None,
        id: "g".into(),
        name: "g".into(),
        members: vec!["n".into()],
        inputs: vec![],
        outputs: outputs.map(String::from).into(),
    });
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".to_string()];
    live.refresh(&ids).unwrap();
    let display = &look(&mut live, &ids, None).displays["n"];
    let ports = [0, 1, 2].map(|i| &display["lines"][i]["port"]);
    assert_eq!(ports, [&json!("=count"), &json!(">image"), &json!("?")]);
    assert!(
        display["lines"][2]
            .to_string()
            .contains("$gemma.hand press ?")
    );
}

#[test]
fn a_control_edits_one_entry_of_a_list_and_shows_what_a_cable_brings() {
    let mut engine = editor();
    engine
        .fixture(
            "far",
            "export default class { static test = 'out list:vector2[]'; execute() { return { list: [[1, 2], [3, 4], [5.5, 6]] }; } }",
        ).unwrap();
    engine
        .fixture(
            "list",
            r#"import { field } from "@gemma/ui"; export default class {
                at = 1;
                points = [[10, 20], [30, 40]];
                static test = 'fields at:number points:vector2[]; in at points';
                display({at}) { return field("points." + at + ".0", {label:"X"}); }
            }"#,
        )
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
    assert_eq!(figure(&display["card"]["root"]), ["30", "", "30"]);
    graph.nodes[1].config.insert("at".into(), json!(2));
    live.update(&graph).unwrap();
    assert_eq!(figure(&show(&mut live)["card"]["root"]), ["—", "", ""]);
    graph.connections = vec![common::wire(["far", "list", "n", "points"])].into();
    live.update(&graph).unwrap();
    let display = show(&mut live);
    assert_eq!(display["error"], Value::Null, "{display}");
    assert_eq!(figure(&display["card"]["root"]), ["5.5", "", ""]);
}

#[test]
fn hourglass_finishes_its_cycle_after_delivery_and_ignores_bypass() {
    let mut engine = editor();
    common::with_defaults(&mut engine, "delay", json!({"value": 1}));
    let mut graph = single("delay");
    graph.nodes[0].config.insert("delay".into(), json!(2.1));
    let mut live = engine.live(&graph).unwrap();
    let view = |live: &mut gemma::LiveGraph, ms| {
        let at = Duration::from_millis(ms);
        assert!(live.advance_to(at, 5000).unwrap().reached);
        let display = &look(live, &["n".into()], None).displays["n"];
        assert!(display["error"].is_null(), "{display}");
        display["card"]["face"]["children"][0]["canvas"].clone()
    };
    let [idle, flip, mid] = [0, 150, 450].map(|ms| view(&mut live, ms));
    assert_ne!(idle, mid);
    assert_ne!(flip, mid);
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
    assert_eq!(view(&mut live, 1650), mid);
    assert_ne!(view(&mut live, 2100), idle);
    assert_eq!(view(&mut live, 2400), idle);
    graph.nodes[0].config.insert("delay".into(), json!(0));
    graph.nodes[0].config.insert("value".into(), json!(2));
    live.update(&graph).unwrap();
    assert_eq!(view(&mut live, 2850), idle);
}

#[test]
fn a_growing_card_places_its_inputs_and_keeps_their_values_through_an_edit() {
    let mut engine = editor();
    engine
        .fixture("list", common::library_node("list"))
        .unwrap();
    let mut graph = single("list");
    graph.nodes[0].config.insert("in0".into(), json!(0.35));
    graph.nodes[0].config.insert("in2".into(), json!(0.35));
    let mut live = engine.live(&graph).unwrap();
    for (slot, expected) in [("in1", [1, 0, 1, 1]), ("in3", [1, 0, 2, 1])] {
        graph.nodes[0].open.insert(slot.into());
        live.update(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let display = &look(&mut live, &["n".into()], None).displays["n"];
        assert!(display["error"].is_null(), "{display}");
        let text = display.to_string();
        let open = graph.nodes[0].open.iter().map(String::as_str);
        for name in ["in", "in0", "in2"].into_iter().chain(open) {
            assert_eq!(text.matches(&format!(r#""input":"{name}""#)).count(), 1);
        }
        let jackets = ["#d2584a", "#3f9d68", "#59656a", "#4a86cc"];
        assert_eq!(jackets.map(|jacket| text.matches(jacket).count()), expected);
    }
}

#[test]
fn repeat_labels_show_every_sample_to_three_digits() {
    let mut engine = editor();
    common::with_defaults(&mut engine, "repeat", json!({"list": []}));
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

#[test]
fn times_are_read_in_every_form_and_come_back_exact() {
    let mut engine = editor();
    engine
        .fixture(
            "timer",
            r#"import {field} from "@gemma/ui"; export default class {
        time = 1;
        static test = 'fields time:{"type":"number","unit":"s"}; in time';
        display() { return field("time",{ min:0.00001 }); }
    }"#,
        )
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
        let shown = figure(&frame.displays["n"]["card"]["root"]);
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

#[test]
fn a_dragged_number_lands_on_round_values() {
    let mut engine = editor();
    engine
        .fixture(
            "n",
            "export default class { x = -1; static test = 'fields x:number; in x'; }",
        )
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
            json!({"min":1,"max":65535,"step":1,"words":true}),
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

#[test]
fn moving_fields_do_not_take_over_another_animation() {
    let mut engine = editor();
    engine
        .fixture_at(
            "meter",
            r#"import { field, plate, travel } from "@gemma/ui";
            export default class {
              alpha = 1;
              static test = 'fields alpha:number; in alpha; out value:number';
              execute() { return { value: performance.now() }; }
              display({ alpha }) { return plate(field("value").opacity(travel("value", alpha))); }
          }"#,
            None,
        )
        .unwrap();
    let mut graph = single("meter");
    let mut live = engine.live(&graph).unwrap();
    let mut presenter = gemma::Presenter {
        motion: true,
        ..Default::default()
    };
    for time in [0, 25, 50, 75, 100] {
        if time == 50 {
            graph.nodes[0].config.insert("alpha".into(), json!(0.5));
            live.update(&graph).unwrap();
        }
        live.advance_to(Duration::from_millis(time), 32).unwrap();
        let frame = arrived(&mut live, &mut presenter, &["n".into()]);
        let face = common::face(&frame, "n");
        assert!(face["error"].is_null(), "{time} ms {face}");
        let body = &face["card"]["face"];
        let text = body[1]
            .as_str()
            .unwrap_or_else(|| figure(&body["children"][0])[0]);
        assert_eq!(text, time.to_string());
    }
}

#[test]
fn moving_fields_follow_the_names_in_memory() {
    let mut engine = editor();
    engine
        .fixture_at(
            "meter",
            r##"import { field, plate } from "@gemma/ui";
            export default class {
              static test = 'out value:number';
              execute() {
                const value = performance.now();
                if (value >= 25) this.marked = true;
                if (value >= 150) this.items = value >= 200 ? [1, 2] : [1];
                return { value: Math.min(value, 125) };
              }
              display() {
                const red = this.items ? this.items.length === 2 : this.marked;
                return plate(field("value").color(red ? "#ff0000" : "#00ff00"));
              }
          }"##,
            None,
        )
        .unwrap();
    let mut live = engine.live(&single("meter")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for time in (0..=200).step_by(25) {
        live.advance_to(Duration::from_millis(time), 32).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let field = &frame.displays["n"]["card"]["face"]["children"][0];
        let color = if matches!(time, 0 | 150 | 175) {
            "#00ff00"
        } else {
            "#ff0000"
        };
        assert_eq!(field["style"]["text"]["color"], color, "{time} ms {field}");
    }
}

#[test]
fn moving_fields_keep_their_units_and_follow_the_display() {
    let mut engine = editor();
    engine
        .fixture(
            "meter",
            r#"import { field, plate } from "@gemma/ui";
            export default class {
              static test = 'out time:{"type":"number","unit":"ms"}';
              execute() { return { time: performance.now() }; }
              display() { return plate(field("time", { label: "" })); }
          }"#,
        )
        .unwrap();
    let mut live = engine.live(&single("meter")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for time in [0, 25, 50] {
        live.advance_to(Duration::from_millis(time), 32).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let field = &frame.displays["n"]["card"]["face"]["children"][0];
        assert_eq!(figure(field), [time.to_string().as_str(), "ms", ""]);
    }
}

#[test]
fn number_profiles_reload_in_the_presenter_and_live_editor() {
    let mut engine = editor();
    engine
        .fixture(
            "gain",
            r#"import {field} from "@gemma/ui"; export default class {
        level = 2;
        static test = 'fields level:number; in level';
        display() { return field("level"); }
    }"#,
        )
        .unwrap();
    let mut live = engine.live(&single("gain")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for factor in [3, 5] {
        let source = format!(
            r#"{}
          numberProfiles.default = {{
            format: n => ({{text:String(n*{factor}),unit:"db"}}),
            parse: text => Number(text)/{factor},
            least: () => {factor}
          }};"#,
            embedded_ui()
        );
        live.install_ui(&source).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let shown = &frame.displays["n"]["card"]["root"];
        let text = (2 * factor).to_string();
        assert_eq!(figure(shown), [text.as_str(), "db", &text]);
        let mut edit = |mut gesture: Value| {
            gesture["binding"] = "level".into();
            gesture["rules"] = json!({});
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

#[test]
fn number_profiles_preserve_edit_tokens_and_numeric_types() {
    let mut engine = editor();
    engine
        .fixture(
            "fields",
            r#"import {field} from "@gemma/ui"; export default class {
      level = 1.2345678901234567;
      ratio = 0.29;
      time = 0.0000010000000000000002;
      count = 32.5;
      big = 1e120;
      tiny = -1e-110;
      items = [0.123456789];
      sum = 0.1+0.2;
      percent = 0.29000000000000004;
      point = [2.5, 0];
      static test = 'fields level:number ratio:{"type":"number","unit":"%"} time:{"type":"number","unit":"s"} count:{"type":"number","step":1,"span":[0,50]} big:number tiny:number items:number[] sum:number percent:{"type":"number","unit":"%"} point:{"type":"vector","length":2,"items":{"type":"number"},"step":1,"min":0.5,"max":5}; in level ratio time count big tiny items sum percent point';
      display() { return gp.row().children(["level","ratio","time","count","big","tiny","items.0","sum","percent","point.0"].map(key=>field(key,{label:""}))); }
  }"#,
        ).unwrap();
    let mut live = engine.live(&single("fields")).unwrap();
    let frame = look(&mut live, &["n".into()], None);
    let d = &frame.displays["n"];
    assert_eq!(d["error"], Value::Null, "{d}");
    let w = &d["card"]["root"]["children"];
    let shown = [
        "1.2346", "29", "0.001", "32.5", "1e120", "-1e-110", "0.1235", "0.3", "29",
    ];
    for (i, text) in shown.into_iter().enumerate() {
        assert_eq!(figure(&w[i])[0], text);
    }
    assert_eq!(figure(&w[1]), ["29", "%", "29"]);
    assert_eq!(figure(&w[7])[2], "0.30000000000000004");
    for i in 0..shown.len() {
        let typed = &w[i]["children"][0]["edit"];
        let changed = live.ui_action("n", "$gemma.edit", typed).unwrap().values;
        assert!(changed.is_empty(), "{changed:?}");
    }
    assert_eq!(figure(&w[9])[0], "2.5");
    for (i, text, expected) in [
        (3, "405.7", json!({"count":405.7})),
        (9, "3.7", json!({"point":[3.7,0.5]})),
        (9, "7", json!({"point":[5,0.5]})),
    ] {
        let mut edit = w[i]["children"][0]["edit"].clone();
        edit["text"] = json!(text);
        let changed = live.ui_action("n", "$gemma.edit", &edit).unwrap().values;
        assert_eq!(json!(changed), expected);
    }
    let parts = w[3]["children"][0]["children"].as_array().unwrap();
    let mut ruler = parts.last().unwrap()["drag"].clone();
    ruler["at"] = json!(0.4637);
    for (fine, expected) in [(1., json!(23)), (0.1, json!(23.2))] {
        ruler["fine"] = json!(fine);
        let changed = live.ui_action("n", "$gemma.edit", &ruler).unwrap().values;
        assert_eq!(json!(changed), json!({"count":expected}));
    }
}

#[test]
fn a_card_can_go_without_a_failed_picture_but_never_hides_an_error() {
    let ink = r#"export default class {
        torn = true;
        static test = 'fields torn:boolean; in torn; out image:texture';
        execute({ torn }) { return { image: { width: 1, height: 1, data: () => {
            if (torn) throw Error("torn ink");
            return new Uint8Array([1, 2, 3, 4]);
        } } }; }
    }"#;
    let card = |extra: &str, body: &str| {
        format!(
            r#"import {{ words }} from "@gemma/ui"; export default class {{ {extra}
                gain = 1;
                static test = 'fields gain:number; in gain image:texture';
                display(given) {{
                    const tell = () => {{
                        try {{ return glance(given.image).data.join(); }}
                        catch (error) {{ return words(given.image) + ": " + error.message; }}
                    }};
                    {body}
                }}
            }}"#
        )
    };
    let own = "{ width: 1, height: 1, data: () => { throw Error('own slip'); } }";
    let cards = [
        ("body", "", "return gp.text(tell()).edit('gain');".into()),
        (
            "face",
            "",
            "return gp.canvas(({draw})=>draw.text(tell(),0,9), {width:60,height:20}).edit('gain');"
                .into(),
        ),
        ("slip", "", "tell(); return gp.text(nothing);".into()),
        (
            "own",
            "",
            format!("return gp.text(glance({own}).data.join());"),
        ),
    ];
    let mut engine = editor();
    engine.fixture("ink", ink).unwrap();
    for (kind, extra, body) in &cards {
        engine.fixture(kind, card(extra, body)).unwrap();
    }
    let ids: Vec<String> = (cards.iter().map(|card| card.0))
        .map(String::from)
        .collect();
    let graph = |torn: bool| -> Graph {
        let fed = |id: &String| {
            let node = json!({"kind":id,"inputs":{"image":"ink.image"}});
            (id.clone(), node)
        };
        let mut nodes: Value = ids.iter().map(fed).collect();
        nodes["ink"] = json!({"kind":"ink","values":{"torn":torn}});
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
                assert_eq!(shown[id]["card"], Value::Null, "{id}");
            }
            let here =
                look(&mut live, &["body".into()], None).displays["body"]["media_error"].clone();
            assert_eq!(here.to_string().contains("torn ink"), torn, "{here}");
            assert_eq!(!shown["slip"]["media_error"].is_null(), torn);
            assert!(shown["own"]["media_error"].is_null());
        }
    }
}

#[test]
fn a_card_holds_any_number_of_jacks_on_one_box() {
    let mut engine = editor();
    engine
        .fixture(
            "bank",
            r#"
        export default class {
          static test = 'in list*?:number';
          display({list}) { return list.reduce((part, _, i) => part.ports({input:"list" + i}), gp.text("Bank")); }
      }
    "#,
        ).unwrap();
    let mut graph = single("bank");
    graph.nodes[0].open = (0..300).map(|i| format!("list{i}")).collect();
    let mut live = engine.live(&graph).unwrap();
    let display = &look(&mut live, &["n".into()], None).displays["n"];
    assert!(display["error"].is_null(), "{display}");
    let root = &display["card"]["root"];
    assert_eq!(root["anchors"].as_array().unwrap().len(), 300);
}

#[test]
fn an_alarm_shows_every_digit_of_a_long_time() {
    let mut engine = editor();
    engine
        .fixture(
            "times",
            r#"import { countdown } from "@gemma/motion/alarm-face.ts"; import { column } from "@gemma/ui"; export default class {
              left = 0;
              static test = 'fields left:number; in left; out remaining:number ringing:boolean';
              execute() { return {remaining: 0, ringing: false}; }
              display({left}) { return column(countdown(left, false)); }
          }"#,
        ).unwrap();
    let ids = ["a", "b", "c", "d", "e"].map(String::from);
    let times = [95, 35_999, 360_000, 360_001, 3_600_001];
    let nodes = ids.iter().zip(times);
    let nodes = nodes.map(|(id, left)| {
        (
            id.clone(),
            json!({"kind": "times", "values": {"left": left}}),
        )
    });
    let graph = common::graph(Value::Object(nodes.collect()));
    let mut live = engine.live(&graph).unwrap();
    let frame = look(&mut live, &ids, None);
    let faces = ids.map(|id| {
        let face = &frame.displays[&id];
        assert!(face["error"].is_null(), "{face}");
        face["card"]["root"].to_string()
    });
    for (at, face) in faces.iter().enumerate() {
        assert!(!faces[..at].contains(face));
    }
}
fn playing_picture(live: &mut gemma::LiveGraph, change: bool) -> gemma::PreviewFrame {
    let mut painter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut first = true;
    live.step().unwrap();
    until(|| {
        let view = gemma::PreviewView {
            rate: Some(1.),
            ..Default::default()
        };
        let draw = live.prepare_changes(["n".into()].into(), None, false, view, basis.ticket());
        let frame = draw(&mut painter).unwrap();
        assert!(basis.update(frame.basis.clone()));
        if !frame.late {
            return Ok(frame);
        }
        live.play_to(Duration::ZERO).unwrap();
        if first && change {
            live.step().unwrap();
        }
        first = false;
        Err("late")
    })
}

#[test]
fn a_new_still_gets_its_turn_while_the_previous_picture_is_pending() {
    let mut engine = editor();
    engine.fixture("pending", r#"let first = true;
        export default class {
            static test = 'out image:texture';
            execute() {
                if (!first) return { image: { width: 1, height: 1, data: Uint8Array.of(90,90,90,255) } };
                first = false;
                performance.now();
                return { image: { width: 2048, height: 2048, data: new Uint8Array(2048*2048*4).fill(255) } };
            }
            display(_, result) { return gp.image(result.image, { width: 1, height: 1 }); }
        }"#).unwrap();
    let mut live = engine.live(&single("pending")).unwrap();
    let frame = playing_picture(&mut live, true);
    assert!(
        frame
            .prints
            .iter()
            .any(|(_, pixels)| **pixels == [90, 90, 90, 255]),
        "{:?}",
        frame.displays
    );
}

#[test]
fn a_picture_on_a_group_output_waits_for_its_pixels() {
    let mut engine = editor();
    engine.fixture("slow", r#"export default class {
        static test = 'out image:texture';
        execute() { return {image:{width:2048,height:2048,data:new Uint8Array(2048*2048*4).fill(255)}}; }
        display() { return gp.div(); }
    }"#).unwrap();
    let graph = serde_json::from_value(
        json!({"nodes":{"group":{"nodes":{"n":{"kind":"slow"}},"outputs":{"image":"n.image"}}}}),
    )
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let frame = playing_picture(&mut live, false);
    assert!(
        frame.prints.iter().any(|(_, pixels)| pixels[0] == 255),
        "{:?}",
        frame.displays
    );
}

#[test]
fn a_picture_added_to_a_group_output_follows_the_zoom() {
    let mut engine = editor();
    engine.fixture("photo", r#"export default class {
        static test = 'out image:texture';
        execute() { return {image:{width:600,height:400,data:new Uint8Array(600*400*4).fill(255)}}; }
        display() { return gp.div(); }
    }"#).unwrap();
    let mut live = engine.live(&single("photo")).unwrap();
    live.step().unwrap();
    let mut painter = gemma::Presenter::default();
    let mut basis = gemma::Basis::default();
    let mut draw = |live: &mut gemma::LiveGraph, density| {
        let view = gemma::PreviewView {
            density: Some(density),
            ..Default::default()
        };
        let frame = live.prepare_changes(["n".into()].into(), None, false, view, basis.ticket())(
            &mut painter,
        )
        .unwrap();
        assert!(basis.update(frame.basis));
        frame
            .prints
            .iter()
            .next()
            .map(|(_, pixels)| pixels.len() / 4)
    };
    assert_eq!(draw(&mut live, 1.), None);
    let group =
        common::graph(json!({"g":{"nodes":{"n":{"kind":"photo"}},"outputs":{"image":"n.image"}}}));
    live.update(&group).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    let small = draw(&mut live, 1.).unwrap();
    assert_eq!(draw(&mut live, 2.), Some(4 * small));
    assert_eq!(draw(&mut live, 3.), Some(600 * 400));
}
