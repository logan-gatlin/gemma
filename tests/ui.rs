mod common;
use gemma::{Engine, Graph, embedded_ui};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

fn editor() -> Engine {
    Engine::for_editor(include_str!("../src/prelude.js"), Duration::from_secs(2)).unwrap()
}

fn single(kind: &str) -> Graph {
    serde_json::from_value(json!({"nodes":[{"id":"n","kind":kind}]})).unwrap()
}

#[tokio::test]
async fn symbolic_readouts_keep_their_tree_across_samples() {
    let mut engine = editor();
    engine
        .register(
            "meter",
            r##"
        let calls = 0;
        export default {
          inputs:{ gain:input(number(), 2) }, outputs:{level:number()},
          execute:({inputs}) => ({level:performance.now() / 1000 * inputs.gain}),
          display() {
            return [ui.column([
              ui.ports(ui.field(gp.text(++calls)), {input:"gain"}),
              ui.details([ui.fill({width:180,height:68}, gp.column().gap(4).children([
                gp.text("Level").height(28),
                gp.readout(ui.output("level")).ports({output:"level",at:0.75}),
              ]))], {id:"meter"})
            ])];
          },
        }"##,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("meter")).unwrap();
    let ids = ["n".to_string()];
    let mut tree = Value::Null;
    for time in 0..=3 {
        live.refresh_at(&ids, Duration::from_secs(time)).unwrap();
        let d = &live.displays(&ids).unwrap()["n"];
        assert_eq!(d["error"], Value::Null, "{d}");
        assert_eq!(d["readouts"]["output:level"], (time * 2).to_string());
        assert_eq!(d["numeric"]["output:level"], format!("{}.000", time * 2));
        if time == 0 {
            tree = d["widgets"].clone();
        }
        assert_eq!(tree, d["widgets"]);
    }
    let children = &tree[0]["children"];
    assert_eq!(children[0]["widget"]["root"]["text"], "1");
    assert_eq!(
        children[1]["children"][0]["root"]["children"][1]["anchors"],
        json!([{"output":"level","at":0.75}])
    );
}

#[tokio::test]
async fn nested_elements_share_the_validation_of_ports_and_actions() {
    let mut engine = editor();
    engine.register("bad",r#"
        export default {
          inputs:{a:number()}, outputs:{v:number()}, config:{bad:0,flag:true},
          execute:() => ({v:3}),
          display(context) {
            const field = gp.text("a");
            switch(context.config.bad) {
              case 1: return [ui.details([ui.ports(ui.field(field.ports({input:"a"})),{input:"a"})])];
              case 2: field.ports({output:"wrong"}); break;
              case 3: field.ports({input:"a",at:1.01}); break;
              case 4: field.ports({}); break;
              case 5: field.onPress(ui.action("unknown")); break;
              case 6: field.onPress(ui.flip("bad")); break;
              case 7: field.onDrag(ui.dragX("bad",{min:3,max:2})); break;
              case 8: return [ui.fixed(0,12,field)];
              case 9: return [ui.field(gp.readout(ui.output("missing")))];
              case 10: field.onPress(ui.hold("flag")).onDrag(ui.dragY("bad")); break;
              case 11: return [ui.field(gp.canvas(async () => {}))];
              case 12: return [ui.grid([[ui.text("a")],[]])];
              case 13: return [ui.row([], {gap:-2})];
              case 14: return [ui.column([], {align:"between"})];
              case 15: return [ui.grid([[ui.text("a")]], {columnGap:4.5})];
              case 16: return [ui.row([], {gpa:7})];
              case 17: return [ui.column([], {justify:"end"})];
              case 18: return [ui.number("bad", {compact:true,standalone:true})];
              case 19: return [ui.vectorEditor("bad", {compact:true})];
              case 20: field.onDrag(ui.flick("bad")); break;
              case 21: field.onPress(ui.flick("flag")); break;
              case 22: field.onDrag(ui.scrub("flag")); break;
              case 23: field.onDrag(ui.scrub("bad",{step:0})); break;
              case 24: gp.linear("red","green",Infinity); break;
              case 25: return [ui.row([], {gap:"tiny"})];
              case 26: return [ui.legend("  ")];
              case 27: return [instruments.plate(30,p=>p.input(31))];
              case 28: return [instruments.plate(30,p=>{p.output(8);p.output(12)})];
              case 29: return [ui.field(field, {label:1})];
              case 30: return [ui.slider("bad", {min:0,max:2,standalone:true})];
              case 31: return [instruments.numberFace(context, "bad", {height:48,header:48}, ()=>{})];
              case 32: return [instruments.numberFace(context, "bad", {}, "missing")];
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
        "drag range",
        "Slot width",
        "unknown output",
        "press or a drag",
        "synchronous",
        "equal, nonempty rows",
        "gap must be",
        "Invalid column align",
        "columnGap must be",
        "Unknown row option",
        "Unknown column option",
        "compact field",
        "Compact layout",
        "boolean setting",
        "gesture",
        "number setting",
        "scrub bounds",
        "gradient angle",
        "gap must be",
        "nonempty legend",
        "on the plate",
        "Duplicate output guide",
        "slot label",
        "Standalone registers",
        "below its header",
        "number face painter",
    ];
    let nodes = (0..reasons.len())
        .map(|i| json!({"id":format!("n{i}"),"kind":"bad","config":{"bad":i}}))
        .collect::<Vec<_>>();
    let graph = serde_json::from_value(json!({"nodes":nodes})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = live.interfaces().keys().cloned().collect::<Vec<_>>();
    let frame = live.render(&ids).unwrap();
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
async fn actions_propose_atomic_patches_and_cannot_overwrite_driven_channels() {
    let mut engine = editor();
    engine
        .register(
            "source",
            "export default {outputs:{out:number()},execute:()=>({out:0.75})}",
        )
        .await
        .unwrap();
    engine.register("pad",r#"
        export default {
          inputs:{level:input(number(),0.1), tint:input(rgb(),[0,0.2,0])}, config:{count:0},
          actions:{
            move(event) {
              if(!Object.isFrozen(event) || !Object.isFrozen(event.config.tint)) throw Error("mutable input");
              return {level:event.x, tint:[event.x,event.y,1], count:event.config.count+1};
            },
            invalid:()=>({unknown:1}),
            async later(){return {count:5}},
          },
          display:[ui.field(gp.text("Move").onDrag(ui.action("move"))), ui.field(gp.text("Go").onPress(ui.action("move", {by:2})))]
        }"#).await.unwrap();
    let graph = serde_json::from_value(json!({
        "nodes":[{"id":"src","kind":"source"},{"id":"pad","kind":"pad"}],
        "connections":(["level","tint.g"].map(|port|json!({"from":{"node":"src","port":"out"},"to":{"node":"pad","port":port}})))
    })).unwrap();
    let mut live = engine.live(&graph).unwrap();
    let event = json!({"x":0.4,"y":0.7,"gesture":"drag","shift":true});
    let patch = live.ui_action("pad", "move", &event).unwrap();
    assert_eq!(
        serde_json::to_value(&patch).unwrap(),
        json!({"tint":[0.4,0.2,1],"count":1})
    );
    assert_eq!(live.interfaces()["pad"].config["count"], 0);
    let widgets = &live.displays(&["pad".into()]).unwrap()["pad"]["widgets"];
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
async fn replacing_the_toolkit_keeps_the_clock_plot_and_running_module() {
    let mut engine = editor();
    let toolkit = |heading: &str| {
        format!(
            "{}\ncomponents.Heading = p => ui.field(gp.text('{heading} ' + p));",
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
          display:[ui.component("Heading","live"),ui.plot(ui.output("n")),ui.readout(ui.output("seconds"), {label:"Time"})]
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("clock")).unwrap();
    let ids = ["n".into()];
    live.install_ui(&toolkit("Original")).unwrap();
    for t in [0, 25, 50] {
        live.advance_to(Duration::from_millis(t), 32).unwrap();
        live.present(&ids, None).unwrap();
    }
    let before = live.present(&ids, None).unwrap();
    let original = &before.displays["n"];
    assert_eq!(
        original["widgets"][0]["root"]["text"], "Original live",
        "{original}"
    );
    assert_eq!(original["plots"]["output:n"].as_array().unwrap().len(), 3);
    assert_eq!(original["readouts"]["output:seconds"], "0.05");
    live.install_ui(&toolkit("Updated")).unwrap();
    assert!(live.install_ui("let x = ;").is_err());
    let after = live.present(&ids, None).unwrap();
    let changed = &after.displays["n"];
    assert_eq!(changed["widgets"][0]["root"]["text"], "Updated live");
    for key in ["plots", "readouts", "output"] {
        assert_eq!(original[key], changed[key]);
    }
    live.advance_to(Duration::from_millis(75), 32).unwrap();
    let next = live.present(&ids, None).unwrap();
    assert!(next.displays["n"]["output"]["n"].as_u64() > changed["output"]["n"].as_u64());
}

#[tokio::test]
async fn package_imports_in_validation_use_the_last_accepted_toolkit() {
    let source = r#"
        import { gp, ui } from "@gemma/core";
        export default {display: () => [ui.component("Tag"), ui.field(gp.text("direct"))]};
    "#;
    let mut live = editor().live(&Graph::default()).unwrap();
    let toolkit = gemma::ui_source(
        [(
            "tag.js".into(),
            "components.Tag = () => ui.field(gp.text('accepted'))".into(),
        )]
        .into(),
    );
    live.install_ui(&toolkit).unwrap();
    live.register("tagged", source).await.unwrap();
    assert!(live.install_ui("components.Tag = ;").is_err());
    let mut validation = live.validation(None).unwrap();
    validation.register("tagged", source).await.unwrap();
    let (_, preview) = validation.template("tagged").unwrap();
    assert_eq!(
        preview["widgets"][0]["root"]["text"], "accepted",
        "{preview}"
    );
    assert_eq!(preview["widgets"][1]["root"]["text"], "direct");
    assert_eq!(preview, live.template("tagged").unwrap().1);
}

#[tokio::test]
async fn automatic_anchors_respect_explicit_placement_and_split_component_groups() {
    let mut engine = editor();
    engine
        .register(
            "panel",
            r#"
        export default {
          inputs:{level:input(number(),0), tint:input(rgb(),[0,0,0])},
          outputs:{level:number(), tint:rgb(), signal:number()},
          display:[ui.details([
            ui.fixed(200,120,gp.column().children([
              gp.text("Level").onDrag(ui.dragY("level",{reverse:true})),
              gp.readout(ui.output("signal")),
              gp.text("Red").ports({input:"tint.r",output:"tint.r"}),
              gp.readout(ui.input("tint.g")),
              gp.readout(ui.output("tint.b")),
              gp.readout(ui.output("tint.b")),
            ])),
            ui.ports(ui.text("Out"),{output:"level"}),
          ],{id:"panel"})],
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("panel")).unwrap();
    let d = &live.displays(&["n".into()]).unwrap()["n"];
    assert!(d["error"].is_null(), "{d}");
    let main = &d["widgets"][0]["children"];
    let nodes = &main[0]["root"]["children"];
    assert_eq!(nodes[0]["anchors"], json!([{"input":"level"}]));
    assert_eq!(nodes[1]["anchors"], json!([{"output":"signal"}]));
    assert_eq!(
        nodes[2]["anchors"],
        json!([{"input":"tint.r","output":"tint.r"}])
    );
    assert_eq!(nodes[3]["anchors"], json!([{"input":"tint.g"}]));
    assert!(nodes[4]["anchors"].is_null() && nodes[5]["anchors"].is_null());
    assert_eq!(main[1]["output"], "level");
    let rgb = &d["widgets"][1];
    assert_eq!(rgb["components"], true);
    let rows = rgb["children"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["output"], "tint.g");
    assert!(rows[0]["input"].is_null());
    assert_eq!(rows[1]["input"], "tint.b");
    assert_eq!(rows[1]["output"], "tint.b");
}

#[tokio::test]
async fn toolkit_diagnostics_name_the_edited_file_and_prior_builders_still_work() {
    let mut engine = editor();
    engine
        .register(
            "custom",
            r#"
        const title = gp.text("Title");
        export default {display:()=>[ui.field(gp.row().child(title)), ui.component("Extra")]};
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("custom")).unwrap();
    let script = |s: &str| gemma::ui_source([("extra.js".into(), s.into())].into());
    let broken = live
        .install_ui(&script("components.Extra = ;"))
        .unwrap_err()
        .to_string();
    assert!(broken.contains("ui/extra.js"), "{broken}");
    live.install_ui(&script(
        "components.Extra = () => {\n  throw Error('missing color');\n}",
    ))
    .unwrap();
    let error = &live.displays(&["n".into()]).unwrap()["n"]["error"];
    assert!(
        error.as_str().unwrap().contains("ui/extra.js:2:"),
        "{error}"
    );
    live.install_ui(&script(
        "components.Extra = () => ui.field(gp.text('Updated'))",
    ))
    .unwrap();
    let result = &live.displays(&["n".into()]).unwrap()["n"];
    assert!(result["error"].is_null(), "{result}");
    assert_eq!(result["widgets"][0]["root"]["children"][0]["text"], "Title");
    assert_eq!(result["widgets"][1]["root"]["text"], "Updated");
}

#[tokio::test]
async fn repeated_collapsible_labels_do_not_share_expansion_keys() {
    let mut engine = editor();
    engine
        .register(
            "groups",
            r#"
        export default {
          outputs:{a:number(),b:number()},
          display:[
            ui.details([ui.field(gp.text("A").ports({output:"a"}))],{label:"More"}),
            ui.details([
              ui.details([ui.field(gp.text("B").ports({output:"b"}))],{label:"More"})
            ],{label:"More"})
          ]
        }
    "#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("groups")).unwrap();
    let ids = ["n".into()];
    let keys = |d: &Value| {
        let w = &d["widgets"];
        [
            w[0]["id"].clone(),
            w[1]["id"].clone(),
            w[1]["children"][0]["id"].clone(),
        ]
    };
    let before = keys(&live.displays(&ids).unwrap()["n"]);
    assert_eq!(before[0], "More");
    assert_ne!(before[0], before[1]);
    assert_ne!(before[0], before[2]);
    assert_ne!(before[1], before[2]);
    live.install_ui(&embedded_ui()).unwrap();
    assert_eq!(before, keys(&live.displays(&ids).unwrap()["n"]));
}

#[tokio::test]
async fn lever_pivots_toward_the_printed_digit_and_keeps_its_bearing_fixed() {
    let mut engine = editor();
    engine
        .register(
            "lever",
            r#"
        export default {
          config: {value:false},
          display: ({config}) => [
            ui.toggle("value"),
            instruments.toggle("value", config.value, {compact:true}),
          ],
        }"#,
        )
        .await
        .unwrap();
    let graph = serde_json::from_value(json!({"nodes":[
        {"id":"down","kind":"lever"},
        {"id":"up","kind":"lever","config":{"value":true}}
    ]}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let frame = live.render(&["down".into(), "up".into()]).unwrap();
    let center = |shape: &Value, axis: &str, size: &str| {
        shape[axis].as_f64().unwrap() + shape[size].as_f64().unwrap() / 2.
    };
    for index in 0..2 {
        let mut travel = vec![];
        for id in ["down", "up"] {
            let display = &frame.displays[id];
            assert!(display["error"].is_null(), "{display}");
            let face = &display["widgets"][index]["root"]["canvas"];
            let commands = face["commands"].as_array().unwrap();
            let digits: Vec<_> = commands.iter().filter(|cmd| cmd["op"] == "text").collect();
            assert_eq!(digits.len(), 2);
            let one = digits.iter().find(|d| d["text"] == "1").unwrap();
            let zero = digits.iter().find(|d| d["text"] == "0").unwrap();
            let pivot = commands
                .iter()
                .find(|c| c["op"] == "rect" && c["width"] == c["height"])
                .unwrap();
            let tip = commands
                .iter()
                .find(|c| c["op"] == "rect" && c.get("shadow").is_some())
                .unwrap();
            let axis = face["width"].as_f64().unwrap() / 2.;
            let middle = face["height"].as_f64().unwrap() / 2.;
            assert_eq!(one["x"], axis);
            assert_eq!(zero["x"], axis);
            assert_eq!(center(pivot, "x", "width"), axis);
            assert_eq!(center(pivot, "y", "height"), middle);
            assert_eq!(center(tip, "x", "width"), axis);
            let y = center(tip, "y", "height");
            assert!(tip["y"].as_f64().unwrap() > one["y"].as_f64().unwrap());
            assert!(
                y + tip["height"].as_f64().unwrap() / 2.
                    < zero["y"].as_f64().unwrap() - zero["size"].as_f64().unwrap() * 0.7
            );
            assert_eq!(y < middle, id == "up");
            travel.push(y - middle);
        }
        assert!((travel[0] + travel[1]).abs() < 0.001);
    }
}

#[tokio::test]
async fn isolated_previews_read_committed_values_without_reexecuting_or_sharing_module_state() {
    let mut engine = editor();
    engine.register("watch", r#"
        let calls = 0;
        export default {
            outputs:{now:number(),label:string()},
            execute() { calls++; return {now:performance.now(), label:"\0hello"}; },
            display({output}) {
                if (calls || output("label") !== "\0hello") throw Error("shared runtime or corrupt string");
                return [ui.readout(ui.output("now"), {label:"Time"}),ui.plot(ui.output("now"))];
            }
        }
    "#).await.unwrap();
    let mut live = engine.live(&single("watch")).unwrap();
    let ids = ["n".into()];
    live.advance_to(Duration::from_millis(25), 32).unwrap();
    let first = live.prepare_preview(&ids, None, false);
    live.advance_to(Duration::from_millis(50), 32).unwrap();
    let mut renderer = gemma::Presenter::default();
    let old = first(&mut renderer).unwrap();
    assert_eq!(
        old.displays["n"]["readouts"]["output:now"], "25",
        "{:?}",
        old.displays
    );
    live.install_ui(&embedded_ui()).unwrap();
    let new = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(new.displays["n"]["plots"]["output:now"], json!([25, 50]));
    let mut graph = single("watch");
    graph.simulation_hz = 100;
    live.update(&graph).unwrap();
    live.advance_to(Duration::from_millis(10), 2).unwrap();
    let retimed = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(retimed.displays["n"]["plots"]["output:now"], json!([10]));
    live.reset().unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let reset = live.prepare_preview(&ids, None, false)(&mut renderer).unwrap();
    assert_eq!(reset.displays["n"]["plots"]["output:now"], json!([0]));
}

#[tokio::test]
async fn isolated_previews_preserve_media_and_lazy_pixels() {
    let mut engine = editor();
    engine.register("media", r#"
        export default {
            outputs:{pixels:array(array(vector(4))), image:texture(), sound:audio(), points:mesh({position:vector(3)})},
            execute() {
                const image = createTexture({width:1,height:1}, [255,0,0,255]);
                return {pixels:texturePixels(image), image,
                    sound:createAudio({channels:1,sampleRate:48000},[0.25,-1]),
                    points:createMesh({position:vector(3)},{position:[1,2,3]})};
            },
            display({output}) {
                if (output("pixels")[0][0][0] !== 1 || glance(output("image")).data[3] !== 255 ||
                    readBuffer(output("sound"))[1] !== -1 || readBuffer(output("points"),"position")[2] !== 3)
                    throw Error("invalid data");
                return [ui.readout(ui.output("image"),{label:"Image"})];
            }
        }
    "#).await.unwrap();
    let mut live = engine.live(&single("media")).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let preview =
        live.prepare_preview(&["n".into()], None, false)(&mut gemma::Presenter::default()).unwrap();
    assert_eq!(
        preview.displays["n"]["readouts"]["output:image"], "1 × 1",
        "{:?}",
        preview.displays
    );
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
            color: texture(size), gray: texture(size), depth: texture(size),
            sound: audio(), solid: mesh(solid), none: mesh(plain),
        };
        const make = seed => ({
            color: createTexture(size, bytes(4 * area, seed)),
            gray: createTexture({ ...size, format: "r8" }, bytes(area, seed + 1)),
            depth: createTexture({ ...size, format: "r32f" }, () => floats(area, seed)),
            sound: createAudio({ channels: 1, sampleRate: 48000 }, floats(70001, seed)),
            solid: createMesh(solid, { position: floats(90000, seed), shade: floats(30000, seed + 1) }),
            none: createMesh(plain, { position: [] }),
        });
        const digest = (read, look = readBuffer) => [["color"], ["gray", "r8"], ["depth", "r32f"], ["sound"], ["solid", "position"], ["solid", "shade"], ["none", "position"]]
            .map(([port, attribute]) => Bun.hash(look(read(port), attribute))).join();
        export default {
            config: { seed: 0, stop: "" }, outputs: { ...outputs, digest: string() },
            EXECUTE({ config }) {
                if (config.stop === "simulation") process.exit(1);
                const media = make(config.seed);
                return { ...media, digest: digest(port => media[port]) };
            },
            display({ config, output }) {
                if (config.stop === "display") process.exit(1);
                return [ui.text(output("digest") === digest(output, (media, attribute) => media.texture ? glance(media, attribute).data : readBuffer(media, attribute)) ? "Same " + config.seed : "Different")];
            },
        }"#;
    for (kind, execute) in [("direct", "execute"), ("threaded", "async execute")] {
        let source = source.replace("EXECUTE", execute);
        engine.register(kind, source).await.unwrap();
    }
    let graph = |seed: u32, stop: &str| -> Graph {
        serde_json::from_value(json!({"nodes":[
            {"id":"a","kind":"direct","config":{"seed":seed,"stop":stop}},
            {"id":"b","kind":"threaded","config":{"seed":seed + 50}},
        ]}))
        .unwrap()
    };
    let ids = ["a".to_owned(), "b".to_owned()];
    let mut live = engine.live(&graph(0, "")).unwrap();
    let mut presenter = gemma::Presenter::default();
    for (seed, stop) in [
        (1, ""),
        (2, ""),
        (3, "display"),
        (3, ""),
        (4, "simulation"),
        (5, ""),
        (6, ""),
    ] {
        live.update(&graph(seed, stop)).unwrap();
        let stepped = live.step();
        assert_eq!(stepped.is_err(), stop == "simulation", "{seed}");
        if stepped.is_err() {
            continue;
        }
        assert!(live.settle(Duration::from_secs(30)).unwrap());
        live.step().unwrap();
        let frame = live.prepare_frame(&ids, None, false, None)(&mut presenter);
        assert_eq!(frame.is_err(), stop == "display", "{seed}");
        let Ok(frame) = frame else { continue };
        assert!(frame.errors.is_empty(), "{seed}: {:?}", frame.errors);
        for (id, seed) in [("a", seed), ("b", seed + 50)] {
            let shown = frame.displays[id].get();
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
        config: { seed: 0 }, outputs: { list: array(texture(), 3) },
        execute: ({ config }) => ({ list: [0, 1, 2].map(i => createTexture({ width: 1, height: 1 }, () => {
            if (i === 1) throw Error("torn");
            return new Uint8Array([config.seed, i, 7, 255]);
        })) }),
    }"#;
    engine.register("source", source).await.unwrap();
    let hint = "gets the size only";
    for (kind, pixels) in [("reads", ""), ("declines", "pixels: false,")] {
        let card = format!(
            r#"export default {{ {pixels}
                inputs: {{ list: array(texture(), 3) }},
                display({{ ports }}) {{
                    const look = image => {{
                        try {{ return glance(image).data.join(); }}
                        catch (error) {{ return ["torn", "{hint}"].find(text => String(error).includes(text)) ?? "?"; }}
                    }};
                    return [ui.text((ports.list.value ?? []).map(look).join(" | "))];
                }},
            }}"#
        );
        engine.register(kind, card).await.unwrap();
    }
    let graph = |seed: u32| -> Graph {
        let cable =
            |id: &str| json!({"from":{"node":"s","port":"list"},"to":{"node":id,"port":"list"}});
        serde_json::from_value(json!({
            "nodes":[{"id":"s","kind":"source","config":{"seed":seed}},
                {"id":"a","kind":"declines"}, {"id":"b","kind":"reads"}, {"id":"c","kind":"declines"}],
            "connections":[cable("a"), cable("b"), cable("c")]
        }))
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
        let frame = live.prepare_frame(&ids, None, false, None)(&mut presenter).unwrap();
        for id in &ids {
            let shown = frame.displays[id].get();
            let expected = if id == "b" {
                format!("{seed},0,7,255 | torn | {seed},2,7,255")
            } else {
                [hint; 3].join(" | ")
            };
            assert!(shown.contains(&expected), "{id} at {seed}: {shown}");
        }
    }
}

#[tokio::test]
async fn a_picture_on_a_card_keeps_its_pixels_or_takes_their_mean() {
    let mut engine = editor();
    let source = r#"export default {
        outputs: { color: texture(), gray: texture() },
        execute: () => ({
            color: createTexture({ width: 2, height: 2 }, [10,20,30,255, 200,100,50,128, 9,9,9,0, 0,0,0,255]),
            gray: createTexture({ width: 2, height: 2, format: "r8" }, [0,7,128,255]),
        }),
        display({ output }) {
            const shown = [];
            for (const port of ["color", "gray"]) for (const density of [2, 1]) {
                const { image } = gp.image(output(port), { width: 1, height: 1, density }).build(1, 1);
                shown.push([image.columns, image.rows, ...image.pixels.bytes].join());
            }
            shown.push(glance(output("color")).data.join(), glance(output("gray"), "r8").data.join());
            return [ui.text(shown.join(" "))];
        },
    }"#;
    engine.register("print", source).await.unwrap();
    let mut live = engine.live(&single("print")).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let preview =
        live.prepare_preview(&["n".into()], None, false)(&mut gemma::Presenter::default()).unwrap();
    let shown = &preview.displays["n"];
    assert_eq!(shown["error"], Value::Null, "{shown}");
    let expected = [
        "2,2,10,20,30,255,200,100,50,128,0,0,0,0,0,0,0,255",
        "1,1,44,28,22,160",
        "2,2,0,0,0,255,7,7,7,255,128,128,128,255,255,255,255,255",
        "1,1,98,98,98,255",
        "10,20,30,255,200,100,50,128,9,9,9,0,0,0,0,255",
        "0,7,128,255",
    ];
    assert!(shown.to_string().contains(&expected.join(" ")), "{shown}");
}

#[tokio::test]
async fn a_card_forgets_the_error_of_a_picture_that_was_drawn_after_all() {
    let mut engine = editor();
    let source = r#"let tries = 0;
        export default {
            outputs: { image: texture() },
            execute: () => ({ image: createTexture({ width: 1, height: 1 }, () => {
                if (!tries++) throw Error("out of ink");
                return new Uint8Array([1, 2, 3, 255]);
            }) }),
            display: ({ output }) => [ui.text(mediaError(output("image")) ?? glance(output("image")).data.join())],
        }"#;
    engine.register("ink", source).await.unwrap();
    let mut live = engine.live(&single("ink")).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut card = |live: &mut gemma::LiveGraph| {
        let draw = live.prepare_frame(&["n".into()], None, false, None);
        draw(&mut presenter).unwrap().displays["n"].get().to_owned()
    };
    assert!(card(&mut live).contains("out of ink"));
    live.refresh(&["n".into()]).unwrap();
    live.read_buffer("n", "image", None).unwrap();
    assert!(card(&mut live).contains("1,2,3,255"));
}

#[tokio::test]
async fn a_card_draws_a_waiting_picture_unless_it_never_reads_the_pixels() {
    let mut engine = editor();
    let display = r#"display({ config, output }) {
        const image = output("image");
        return [ui.labelValue("Size", image.texture.width + " × " + image.texture.height),
            ui.labelValue("Pixel", config.read ? glance(image).data.join() : "unread")];
    },"#;
    let declines = format!("pixels: false, {display}");
    for (kind, card) in [("card", display), ("declines", &declines), ("plain", "")] {
        let source = format!(
            r#"globalThis.drawn = 0;
            export default {{
                inputs: {{ read: input(boolean(), true) }}, outputs: {{ image: texture() }}, {card}
                execute: () => ({{ image: createTexture({{ width: 1, height: 1 }}, () => new Uint8Array([++drawn, 2, 3, 4])) }}),
            }}"#
        );
        engine.register(kind, source).await.unwrap();
    }
    let mut live = engine
        .live(
            &serde_json::from_value(json!({"nodes":[
                {"id":"size","kind":"declines","config":{"read":false}}, {"id":"plain","kind":"plain"},
                {"id":"card","kind":"card"}, {"id":"reads","kind":"declines"}
            ]}))
            .unwrap(),
        )
        .unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut show = |id: &str| {
        let preview = live.prepare_preview(&[id.into()], None, false)(&mut presenter).unwrap();
        preview.displays[id].clone()
    };
    for (id, text) in [("size", "1 × 1"), ("plain", ""), ("card", "1,2,3,4")] {
        let shown = show(id);
        assert_eq!(shown["error"], Value::Null, "{shown}");
        assert!(shown.to_string().contains(text), "{id}: {shown}");
    }
    let reads = show("reads");
    let hint = "this node has pixels: false, so its display gets the size only";
    assert!(reads["error"].to_string().contains(hint), "{reads}");

    let source = "export default { pixels: 1 }";
    let error = editor()
        .register("odd", source)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("pixels: expected a boolean"), "{error}");
}

#[tokio::test]
async fn a_card_gets_the_waiting_samples_of_the_ports_that_it_names() {
    let source = r#"globalThis.built = 0;
        globalThis.late = n => createMesh({ x: number() }, () => { built++; return { x: [n] }; }, 1);
        export default {
            outputs: { mesh: mesh({ x: number() }), pair: array(mesh({ x: number() }), 2) },
            execute: () => ({ mesh: late(1), pair: [late(2), late(3)] }),
        }"#;
    let graph = |later: bool| -> Graph {
        serde_json::from_value(json!({
            "nodes":[{"id":"s","kind":"source"},{"id":"n","kind":"card","config":{"later":later}}],
            "connections":[
                {"from":{"node":"s","port":"mesh"},"to":{"node":"n","port":"mesh"}},
                {"from":{"node":"s","port":"pair"},"to":{"node":"n","port":"pair"}}
            ]
        }))
        .unwrap()
    };
    let (one, pair) = ("x(ports.mesh.value)", "...ports.pair.value.map(x)");
    let unlisted = "pixels of this node leaves out this port, so its display gets the size only";
    for (pixels, reads, shown, built) in [
        ("pixels: [],", "", "X:", 0),
        (r#"pixels: ["mesh"],"#, one, "X:1", 2),
        (r#"pixels: ["pair"],"#, pair, "X:2,3", 2),
        ("", pair, "X:2,3", 4),
        (r#"pixels: ["pair"],"#, one, unlisted, 2),
    ] {
        let mut engine = editor();
        engine.register("source", source).await.unwrap();
        let card = format!(
            r#"export default {{ {pixels}
                config: {{ later: false }},
                inputs: {{ mesh: mesh({{ x: number() }}), pair: array(mesh({{ x: number() }}), 2) }},
                outputs: {{ mesh: mesh({{ x: number() }}), built: number() }},
                execute: () => ({{ mesh: late(4), built }}),
                display({{ ports, output }}) {{
                    const x = mesh => readBuffer(mesh, "x")[0];
                    return [ui.labelValue("Text", "X:" + [{reads}].join()), ui.labelValue("Count", output("mesh").vertices)];
                }},
            }}"#
        );
        engine.register("card", card).await.unwrap();
        let mut live = engine.live(&graph(false)).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let mut presenter = gemma::Presenter::default();
        let preview = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let display = preview.displays["n"].to_string();
        assert!(display.contains(shown), "{pixels} {reads}: {display}");
        assert_eq!(shown == unlisted, !preview.displays["n"]["error"].is_null());
        live.update(&graph(true)).unwrap();
        live.refresh(&["n".into()]).unwrap();
        assert_eq!(live.results()["n"]["built"], built, "{pixels}");
    }
}

#[tokio::test]
async fn a_list_that_stays_is_searched_for_waiting_pictures_only_once() {
    let mut engine = editor();
    for (kind, source) in [
        (
            "list",
            r#"globalThis.tries = 0;
            const make = draw => createTexture({ width: 1, height: 1 }, draw);
            export default {
                outputs: { list: array(texture()) },
                execute: () => ({ list: [make(() => new Uint8Array([1, 2, 3, 4])), make(() => { tries++; throw Error("torn"); })] }),
            }"#,
        ),
        (
            "card",
            r#"export default {
                stateful: true, config: { at: 0 },
                inputs: { list: array(texture()), n: input(number(), 0) }, outputs: { tries: number() },
                execute: () => ({ tries }),
                display: ({ config, ports }) => [ui.labelValue("Pixel", glance(ports.list.value[config.at]).data.join())],
            }"#,
        ),
        (
            "number",
            "export default { config: { value: 0 }, outputs: { value: number() }, execute: ({ config }) => ({ value: config.value }) }",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
    }
    let graph = |value: i32| -> Graph {
        let wire =
            |to: &str| json!({"from":{"node":"list","port":"list"},"to":{"node":to,"port":"list"}});
        serde_json::from_value(json!({
            "nodes":[
                {"id":"list","kind":"list"}, {"id":"good","kind":"card"},
                {"id":"torn","kind":"card","config":{"at":1}}, {"id":"number","kind":"number","config":{"value":value}}
            ],
            "connections":[wire("good"), wire("torn"),
                {"from":{"node":"number","port":"value"},"to":{"node":"torn","port":"n"}}]
        }))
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
    let budget = Duration::from_millis(500);
    let mut engine = Engine::for_editor(include_str!("../src/prelude.js"), budget).unwrap();
    let ink = r#"export default {
        config: { slow: true }, outputs: { image: texture() },
        execute({ config: { slow } }) {
            const tick = Math.round(performance.now());
            return { image: createTexture({ width: 1, height: 1 }, () => {
                while (slow) {}
                return new Uint8Array([tick, 2, 3, 4]);
            }) };
        },
    }"#;
    let view = r#"export default {
        inputs: { image: texture() },
        display: ({ ports }) => [ui.labelValue("Pixel", ports.image.value ? glance(ports.image.value).data.join() : "none")],
    }"#;
    let sum = r#"export default {
        inputs: { image: texture() }, outputs: { sum: number() },
        execute: ({ inputs: { image } }) => ({ sum: image && readBuffer(image).reduce((sum, n) => sum + n) }),
    }"#;
    let sketch = r#"export default {
        outputs: { n: number() }, execute: () => ({ n: 7 }),
        display() {
            glance(createTexture({ width: 1, height: 1 }, () => { while (true) {} }));
            return [];
        },
    }"#;
    let kinds = [
        ("ink", ink),
        ("view", view),
        ("sum", sum),
        ("sketch", sketch),
    ];
    for (kind, source) in kinds {
        engine.register(kind, source).await.unwrap();
    }
    let wire = |from: &str, to: &str| json!({"from":{"node":from,"port":"image"},"to":{"node":to,"port":"image"}});
    let mut graph: Graph = serde_json::from_value(json!({
        "simulation_hz": 1000,
        "nodes":[
            {"id":"ink","kind":"ink"}, {"id":"fine","kind":"ink","config":{"slow":false}},
            {"id":"dark","kind":"view"}, {"id":"lit","kind":"view"}, {"id":"sum","kind":"sum"}
        ],
        "connections":[wire("ink", "dark"), wire("fine", "lit")]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let cards = ["dark", "lit"].map(String::from);
    let mut presenter = gemma::Presenter::default();
    let mut show = |live: &mut gemma::LiveGraph, tick| {
        live.advance_to(Duration::from_millis(tick), 1).unwrap();
        live.prepare_preview(&cards, None, false)(&mut presenter).unwrap()
    };
    let frame = show(&mut live, 0);
    let dark = frame.displays["dark"].to_string();
    assert!(dark.contains("ink.execute timed out"), "{dark}");
    assert!(frame.displays["lit"].to_string().contains("0,2,3,4"));
    let frame = show(&mut live, 1);
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["ink"]);
    assert!(frame.displays["dark"].to_string().contains("none"));
    assert!(frame.displays["lit"].to_string().contains("1,2,3,4"));

    let mut read = graph.clone();
    let cable = serde_json::from_value(wire("ink", "sum")).unwrap();
    read.connections.push(cable);
    live.update(&read).unwrap();
    live.reset().unwrap();
    let frame = show(&mut live, 0);
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["ink"]);
    live.update(&graph).unwrap();
    live.reset().unwrap();
    live.refresh_at(&["ink".into()], Duration::ZERO).unwrap();
    for _ in 0..2 {
        let error = live.read_buffer("ink", "image", None).unwrap_err();
        assert!(
            error.to_string().contains("ink.execute timed out"),
            "{error}"
        );
    }
    graph.nodes[0].config.insert("slow".into(), json!(false));
    live.update(&graph).unwrap();
    let frame = show(&mut live, 1);
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert!(frame.displays["dark"].to_string().contains("1,2,3,4"));

    let graph = serde_json::from_value(json!({"nodes":[{"id":"sketch","kind":"sketch"}]})).unwrap();
    live.update(&graph).unwrap();
    let frame = live.render(&["sketch".into()]).unwrap();
    let error = frame.displays["sketch"]["error"].as_str().unwrap();
    assert!(error.starts_with("sketch.display timed out"), "{error}");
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
            assert_eq!(frame.prints[&(number as u32)][1..], [0, 0, 255]);
        }
        *pixels = Value::Null;
    }
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value) {
                    ("commands", Value::Array(commands)) => commands.iter_mut().for_each(fill),
                    ("style" | "hover" | "active" | "image", value) if value.is_u64() => {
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
                stateful:true, config:{rate:1, die:false, quit:false},
                outputs:{level:number(), picture:texture(), note:string()},
                execute({config, previous}) {
                    if (config.die) process.exit(1);
                    const level = (previous?.outputs.level ?? 0) + config.rate;
                    const shade = Math.floor(level / 3) * 20 % 240;
                    return {level, note:"\0" + shade,
                        picture:createTexture({width:1,height:1}, [shade,0,0,255])};
                },
                display({config, output}) {
                    if (config.quit) process.exit(1);
                    const level = output("level") ?? 0, picture = output("picture");
                    const canvas = gp.canvas(({draw}) => {
                        for (let x = 0; x < 40; x += 5) draw.rect(x, 0, 1, 20, {fill:"#101010"});
                        draw.path(`M20 20L${level} 0`, {stroke:"#ffffff"});
                    }, {width:40, height:20});
                    return [
                        ui.fill({width:40, height:20}, gp.div().bg("#202020").child(canvas)),
                        ui.fill({width:4, height:4}, picture ? gp.image(picture, {width:4, height:4}) : gp.div()),
                        ui.text((picture && glance(picture).data[0]) + output("note")),
                        ui.plot(ui.output("level")),
                    ];
                },
            }"##,
        )
        .await
        .unwrap();
    let face = "export default {display: () => [ui.text(String(performance.now()))]}";
    engine.register("face", face).await.unwrap();
    for kind in ["boolean", "rising-edge"] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"gauge","kind":"gauge"},
            {"id":"twin","kind":"gauge"},
            {"id":"lever","kind":"boolean"},
            {"id":"edge","kind":"rising-edge"},
        ],
        "connections":[{"from":{"node":"lever","port":"value"},"to":{"node":"edge","port":"value"}}]
    }))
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
            .insert("value".into(), json!(frame % 8 > 3));
        if frame == 25 {
            graph.nodes.remove(1);
        }
        if frame == 30 {
            let twin = json!({"id":"twin","kind":"gauge","config":{"rate":2}});
            graph.nodes.push(serde_json::from_value(twin).unwrap());
        }
        let faces = 26..34;
        if frame == faces.start {
            let face = json!({"id":"face","kind":"face"});
            graph.nodes.push(serde_json::from_value(face).unwrap());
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
        let source = gemma::Endpoint {
            node: "gauge".into(),
            port: "level".into(),
        };
        let inspect = (frame % 2 == 0).then_some(&source);
        let layout = frame % 7 == 0;
        let at = Some(Duration::from_millis(frame.into()));
        let expected = live.prepare_preview_at(&ids, inspect, layout, at);
        if frame % 6 == 5 {
            drop(live.prepare_frame(&ids, inspect, layout, at));
            continue;
        }
        let actual = live.prepare_frame(&ids, inspect, layout, at);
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
async fn detectors_scroll_both_edges_even_when_no_frame_saw_the_pulse() {
    scrolls_both_edges("changed").await;
    scrolls_both_edges("rising-edge").await;
}

async fn scrolls_both_edges(detector: &str) {
    let mut engine = editor();
    for kind in ["boolean", detector] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"lever","kind":"boolean","config":{"value":false}},{"id":"d","kind":detector,"config":{"width":0.75}}],
        "connections":[{"from":{"node":"lever","port":"value"},"to":{"node":"d","port":"value"}}]
    })).unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.advance_before(Duration::from_secs(1), 1000).unwrap();
    graph.nodes[0].config.insert("value".into(), json!(true));
    live.update(&graph).unwrap();
    let done = live.advance_to(Duration::from_secs(2), 1001).unwrap();
    assert!(done.reached && done.continuous);
    let marked = detector != "changed";
    let (left, step) = if marked { (34., 0.041) } else { (14., 0.046) };
    let mut presenter = gemma::Presenter::default();
    let mut view = |ms| {
        let display =
            live.prepare_preview_at(&["d".into()], None, false, Some(Duration::from_millis(ms)))(
                &mut presenter,
            )
            .unwrap();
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
        (display.animate, edges, arrows)
    };
    let (moving, first, arrows) = view(2000);
    assert!(moving);
    assert_eq!(arrows, if marked { vec![first[0][0]] } else { vec![] });
    assert_eq!(first.len(), 2, "{first:?}");
    assert_eq!(first[0][0], first[1][0]);
    assert_eq!(first[1][1] - first[1][0], 750. * step);
    assert_eq!(view(2000).1, first);
    let (_, later, arrows) = view(2500);
    assert_eq!(first[0][0] - later[0][0], 500. * step);
    assert_eq!(arrows, if marked { vec![later[0][0]] } else { vec![] });
    assert_eq!(later[1][1] - later[1][0], 750. * step);
    assert_eq!(view(6000), (false, vec![], vec![]));
}

#[tokio::test]
async fn detectors_keep_their_history_when_a_cable_comes_or_goes() {
    for detector in ["changed", "rising-edge"] {
        let mut engine = editor();
        for kind in ["boolean", "number", detector] {
            engine
                .register(kind, common::library_node(kind))
                .await
                .unwrap();
        }
        let mut graph: Graph = serde_json::from_value(json!({
            "simulation_hz": 1000,
            "nodes":[
                {"id":"lever","kind":"boolean","config":{"value":false}},
                {"id":"length","kind":"number","config":{"value":0.75}},
                {"id":"d","kind":detector,"config":{"width":0.75}}
            ],
            "connections":[
                {"from":{"node":"lever","port":"value"},"to":{"node":"d","port":"value"}},
                {"from":{"node":"length","port":"value"},"to":{"node":"d","port":"width"}}
            ]
        }))
        .unwrap();
        let cables = graph.connections.clone();
        let mut live = engine.live(&graph).unwrap();
        live.advance_before(Duration::from_secs(1), 1000).unwrap();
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
                let frame =
                    live.prepare_preview_at(&["d".into()], None, false, Some(time))(&mut presenter)
                        .unwrap();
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
            actions: { slide({ start, dx, config, connected }) {
                const level = Math.max(0, Math.min(100, start.level + 100 * dx));
                return connected.includes("level") || level === config.level ? {} : { level };
            } }
        }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[
            {"id":"n","kind":"number","config":{"value":0.5}},
            {"id":"other","kind":"fader"},
            {"id":"d","kind":"fader","config":{"level":100}}
        ],
        "connections":[{"from":{"node":"n","port":"value"},"to":{"node":"d","port":"level"}}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    type Step = (bool, f64, f64);
    let pull = |live: &mut gemma::LiveGraph, id: &str, part: &str, (begin, dx, dy): Step| {
        let event = json!({"gesture":"drag","x":0.5,"y":0.5,"dx":dx,"dy":dy,"begin":begin});
        json!(live.ui_action(id, part, &event).unwrap())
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
    assert_eq!(pull(&mut live, "d", "slide", (false, 0.5, 0.)), json!({}));
    assert_eq!(pull(&mut live, "d", "slide", (false, 0.25, 0.)), moved);
}

#[tokio::test]
async fn a_drag_knows_where_it_began_and_what_came_in_at_that_moment() {
    let mut engine = editor();
    engine
        .register("number", common::library_node("number"))
        .await
        .unwrap();
    engine
        .register(
            "pad",
            r#"export default {
                inputs: { level: input(number(), 5), free: input(number(), 7) }, config: { seen: [] },
                actions: { move: ({ from, inputs, x }) => ({ seen: [from, inputs.level, inputs.free, x] }) },
            }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"n","kind":"number","config":{"value":1}},{"id":"d","kind":"pad"}],
        "connections":[{"from":{"node":"n","port":"value"},"to":{"node":"d","port":"level"}}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["d".to_string()];
    live.refresh(&ids).unwrap();
    let drag = |live: &mut gemma::LiveGraph, x: f64, dx: f64, begin: bool| {
        let event = json!({"gesture":"drag","x":x,"y":0.25,"dx":dx,"dy":0,"begin":begin});
        json!(live.ui_action("d", "move", &event).unwrap())["seen"].clone()
    };
    let pressed = drag(&mut live, 0.5, 0., true);
    assert_eq!(pressed, json!([{"x":0.5,"y":0.25}, 1, 7, 0.5]));
    graph.nodes[0].config.insert("value".into(), json!(2));
    live.update(&graph).unwrap();
    live.refresh(&ids).unwrap();
    let moved = drag(&mut live, 0.75, 0.25, false);
    assert_eq!(moved, json!([{"x":0.5,"y":0.25}, 1, 7, 0.75]));
    let again = drag(&mut live, 0.1, 0., true);
    assert_eq!(again, json!([{"x":0.1,"y":0.25}, 2, 7, 0.1]));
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
            r#"export default {
                inputs: { points: input(array(vector(2)), [[10, 20], [30, 40]]) }, config: { modes: ["a"], at: 1 },
                display: ({ config }) => [
                    ui.item("points", { index: [config.at, 0], label: "X" }),
                    ui.select("modes", { options: ["a", "b", "c"], index: 2, missing: "b" }),
                ],
            }"#,
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"far","kind":"far"},{"id":"n","kind":"list"}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".to_string()];
    let show = |live: &mut gemma::LiveGraph| {
        live.refresh(&ids).unwrap();
        live.render(&ids).unwrap().displays["n"].clone()
    };
    let display = show(&mut live);
    assert_eq!(display["error"], Value::Null, "{display}");
    let text = display.to_string();
    assert!(text.contains(r#""index":[1,0]"#) && text.contains(r#""formatted":"30""#));
    for choice in ["a", "b", "c"] {
        let list = format!(r#""value":["a","b","{choice}"]"#);
        assert_eq!(text.matches(&list).count(), 1, "{choice}: {text}");
    }
    graph.nodes[1].config.insert("at".into(), json!(2));
    live.update(&graph).unwrap();
    let error = show(&mut live)["error"].to_string();
    assert!(
        error.contains("item: expected an index in the array"),
        "{error}"
    );
    graph.connections = serde_json::from_value(
        json!([{"from":{"node":"far","port":"list"},"to":{"node":"n","port":"points"}}]),
    )
    .unwrap();
    live.update(&graph).unwrap();
    let display = show(&mut live);
    assert_eq!(display["error"], Value::Null, "{display}");
    assert!(
        display.to_string().contains(r#""formatted":"5.500""#),
        "{display}"
    );
}

#[tokio::test]
async fn hourglass_finishes_its_cycle_after_delivery_and_ignores_bypass() {
    let mut engine = editor();
    for kind in ["number", "delay"] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"source","kind":"number","config":{"value":1}},
            {"id":"d","kind":"delay","config":{"delay":2.1}},
            {"id":"idle","kind":"delay","config":{"delay":0}}],
        "connections":[{"from":{"node":"source","port":"value"},"to":{"node":"d","port":"value"}},
            {"from":{"node":"source","port":"value"},"to":{"node":"idle","port":"value"}}]
    }))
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
            let canvas = &display["widgets"][0]["widget"]["root"]["canvas"];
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
async fn a_node_can_place_its_variable_inputs_and_a_silent_wire_goes_gray() {
    let mut engine = editor();
    engine
        .register("vector", common::library_node("vector"))
        .await
        .unwrap();
    engine
        .register(
            "n",
            "export default {outputs:{v:number(),none:number()},execute:()=>({v:0.35,none:null})}",
        )
        .await
        .unwrap();
    let graph = serde_json::from_value(json!({
        "nodes":[{"id":"n","kind":"n"},{"id":"v","kind":"vector"}],
        "connections":([("v","in0"),("none","in1"),("v","in2")].map(|(from, to)|
            json!({"from":{"node":"n","port":from},"to":{"node":"v","port":to}})))
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    let display = &live.render(&["v".into()]).unwrap().displays["v"];
    assert_eq!(display["error"], Value::Null, "{display}");
    assert_eq!(display["readouts"]["input:in1"], "null");
    let text = display.to_string();
    for socket in ["in0", "in1", "in2", "in"] {
        assert_eq!(text.matches(&format!(r#""input":"{socket}""#)).count(), 1);
    }
    for (jacket, wires) in [
        ("#d2584a", 1),
        ("#3f9d68", 0),
        ("#59656a", 1),
        ("#4a86cc", 1),
    ] {
        assert_eq!(text.matches(jacket).count(), wires, "{jacket}");
    }
}

#[tokio::test]
async fn repeat_labels_show_every_sample_to_three_digits() {
    let mut engine = editor();
    engine
        .register("repeat", common::library_node("repeat"))
        .await
        .unwrap();
    engine
        .register(
            "list",
            "export default {config:{value:[0]},outputs:({config})=>({value:vector(config.value.length)}),execute:({config})=>({value:config.value})}",
        )
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes":[{"id":"v","kind":"list"},{"id":"r","kind":"repeat"}],
        "connections":[{"from":{"node":"v","port":"value"},"to":{"node":"r","port":"samples"}}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    for (samples, copies, labels) in [
        (json!([10.5, 20.5, 30.5]), 2, ["10.5", "20.5", "30.5"]),
        (json!([-0.35, 0.8, 100.25]), 3, ["-.35", ".8", "100"]),
        (json!([0.25, 1e300, -4e-9]), 1, ["0.25", "1e300", "-4e-9"]),
        (json!([12345, 1.5, 999]), 1, ["12345", "1.5", "999"]),
    ] {
        graph.nodes[0].config.insert("value".into(), samples);
        graph.nodes[1].config.insert("copies".into(), json!(copies));
        live.update(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let display = live.render(&["r".into()]).unwrap().displays["r"].to_string();
        for label in labels {
            let prints = display.matches(&format!(r#""text":"{label}""#)).count();
            assert_eq!(prints, 1 + copies, "{label}: {display}");
        }
    }
}

#[tokio::test]
async fn a_recorder_pen_stands_on_its_curve_and_lifts_where_there_is_no_result() {
    let mut engine = editor();
    let kinds = ["sin", "cos", "tan", "cot", "sec", "csc"];
    for kind in ["number", "trig"] {
        engine
            .register(kind, common::library_node(kind))
            .await
            .unwrap();
    }
    let mut nodes = vec![json!({"id":"n","kind":"number"})];
    let mut wires = vec![];
    for kind in kinds {
        nodes.push(json!({"id":kind,"kind":"trig","config":{"function":kind,"unit":"Degrees"}}));
        wires.push(json!({"from":{"node":"n","port":"value"},"to":{"node":kind,"port":"value"}}));
    }
    let mut graph: Graph =
        serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap();
    let mut live = engine.live(&graph).unwrap();
    for angle in [0., 30., 90., 135., 200., 270., 325., -40., 750.] {
        graph.nodes[0].config.insert("value".into(), json!(angle));
        live.update(&graph).unwrap();
        live.advance_to(Duration::ZERO, 1).unwrap();
        let frame = live.render(&kinds.map(Into::into)).unwrap();
        for kind in kinds {
            let (sin, cos) = f64::to_radians(angle).sin_cos();
            let value = match kind {
                "sin" => sin,
                "cos" => cos,
                "tan" => sin / cos,
                "cot" => cos / sin,
                "sec" => 1. / cos,
                _ => 1. / sin,
            };
            let recorder = &frame.displays[kind]["widgets"][0];
            let (mut marks, mut parts) = (vec![], vec![recorder]);
            while let Some(part) = parts.pop() {
                match part {
                    Value::Object(fields) => {
                        if let Some(Value::Array(commands)) = fields.get("commands") {
                            marks.extend(commands);
                        }
                        parts.extend(fields.values());
                    }
                    Value::Array(items) => parts.extend(items),
                    _ => {}
                }
            }
            let circle = |r: f64| {
                marks.iter().find_map(|mark| {
                    let at = |key| mark[key].as_f64().unwrap_or(f64::NAN);
                    let found =
                        (at("width") - 2. * r).abs() < 0.001 && (at("x") + r - 145.).abs() < 0.001;
                    found.then(|| at("y") + r)
                })
            };
            let holder = circle(4.6).unwrap();
            let none = value.abs() > 1e6;
            assert_eq!(circle(4.).is_none(), none, "{kind} {angle}");
            let lift = if none {
                33.
            } else {
                (value * 18.125).clamp(-33., 33.)
            };
            assert!(
                (45. - lift - holder).abs() < 0.01,
                "{kind} {angle}: {holder}"
            );
            let pin = marks
                .iter()
                .rfind(|mark| {
                    (mark["width"].as_f64().unwrap_or(0.) - 6.8).abs() < 0.001
                        && mark["op"] != "path"
                })
                .unwrap();
            let at = |key: &str| pin[key].as_f64().unwrap() + 3.4;
            assert!((at("y") + 0.5 - holder).abs() < 0.01, "{kind} {angle}");
            if lift.abs() > 29. {
                continue;
            }
            let curve = marks
                .iter()
                .find(|m| m["op"] == "path" && m["strokeWidth"] == 2.4)
                .and_then(|m| m["d"].as_str())
                .unwrap();
            let mut last = (0., 0.);
            let mut crossings = vec![];
            for part in svgtypes::SimplifyingPathParser::from(curve) {
                match part.unwrap() {
                    svgtypes::SimplePathSegment::MoveTo { x, y } => last = (x, y),
                    svgtypes::SimplePathSegment::LineTo { x, y } => {
                        if last.0 < 145. && x >= 145. {
                            crossings.push(last.1 + (y - last.1) * (145. - last.0) / (x - last.0));
                        }
                        last = (x, y);
                    }
                    _ => panic!("unexpected curve segment"),
                }
            }
            assert_eq!(crossings.len(), 1, "{kind} {angle}: {crossings:?}");
            assert!(
                (crossings[0] - holder).abs() < 0.3,
                "{kind} {angle}: {crossings:?} {holder}"
            );
        }
    }
}

#[tokio::test]
async fn alarm_keeps_the_setting_while_counting_and_restores_it_when_ringing() {
    let mut engine = editor();
    engine
        .register("alarm", common::library_node("alarm"))
        .await
        .unwrap();
    let mut graph = single("alarm");
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".to_string()];
    graph.nodes[0]
        .config
        .insert("startPressed".into(), true.into());
    live.update(&graph).unwrap();
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    graph.nodes[0]
        .config
        .insert("startPressed".into(), false.into());
    live.update(&graph).unwrap();
    let mut show = |ms, expected| {
        live.refresh_at(&ids, Duration::from_millis(ms)).unwrap();
        assert_eq!(live.results()["n"]["value"], json!(expected));
        let frame = live.present(&ids, None).unwrap();
        let display = &frame.displays["n"];
        assert!(display["error"].is_null(), "{display}");
        display["widgets"].clone()
    };
    let before = show(250, false);
    let ringing = show(1000, true);
    let restored = show(1100, false);
    assert_ne!(before, restored);
    assert_ne!(ringing, restored);
    let clock = |widgets: &Value| widgets[0]["widget"]["widget"].clone();
    let alarm = clock(&before);
    assert_eq!(alarm["formatted"], "00:00:01.000");
    assert_eq!(alarm["formatted"], clock(&ringing)["formatted"]);
    assert_eq!(before[1], ringing[1]);
    let parse = |text: &str| {
        json!({
            "binding":"time", "profile":"clock", "gesture":{"kind":"parse","text":text}
        })
    };
    for token in ["90.5", "90.5 s", "1:30.5", "00:01:30.500"] {
        assert_eq!(
            live.ui_action("n", "$gemma.number", &parse(token)).unwrap()["time"],
            90.5
        );
    }
    for (token, expected) in [
        ("100", 100.),
        ("1s", 1.),
        ("350ms", 0.35),
        ("1m", 60.),
        ("1.5 MIN", 90.),
        ("2h", 7200.),
        ("-1d", -86400.),
        ("1e-3s", 0.001),
    ] {
        assert_eq!(
            live.ui_action("n", "$gemma.number", &parse(token)).unwrap()["time"].as_f64(),
            Some(expected),
            "{token}"
        );
    }
    for token in ["1:60", "1:60:00", "1::00", "1mi", "1xs"] {
        assert!(live.ui_action("n", "$gemma.number", &parse(token)).is_err());
    }

    for (initial, pixels, expected) in [
        (1., -40.0006, 0.),
        (1., -39.9994, 0.),
        (1., -41.0006, -0.025),
        (1., 60.0009, 2.5),
        (0.00001, 0., 0.00001),
    ] {
        let edit = json!({
            "binding":"time", "profile":"clock",
            "gesture":{"kind":"scrub","initial":initial,"pixels":pixels,"fine":false}
        });
        assert_eq!(
            live.ui_action("n", "$gemma.number", &edit).unwrap()["time"],
            expected
        );
    }

    for (seconds, text) in [
        (62.125, "00:01:02.125"),
        (-3661.001, "-01:01:01.001"),
        (97845.678, "27:10:45.678"),
        (360000., "360000"),
        (0.00001, "0.00001"),
    ] {
        graph.nodes[0].config.insert("time".into(), json!(seconds));
        live.update(&graph).unwrap();
        let alarm = clock(&live.render(&ids).unwrap().displays["n"]["widgets"]);
        assert_eq!(alarm["formatted"], text);
        let token = alarm["editText"].as_str().unwrap();
        assert_eq!(
            live.ui_action("n", "$gemma.number", &parse(token)).unwrap()["time"],
            seconds
        );
    }
}

#[tokio::test]
async fn selecting_a_number_keeps_every_digit_under_the_pointer() {
    let mut engine = editor();
    engine
        .register(
            "meter",
            r#"
        export default {
          config: {level: 67.25}, execute: () => ({}),
          display(ctx) {
            return [instruments.numberFace(ctx, "level", {inlineEntry: true},
              (p, {value, entry}) => p.number(value, {entry}))];
          }
        }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("meter")).unwrap();
    let ids = ["n".into()];
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut positions = |text: &str, selected| {
        presenter.entry = Some(gemma::NumberEntry {
            node: "n".into(),
            key: "level".into(),
            path: String::new(),
            text: text.into(),
            selected,
        });
        let frame = live.prepare_frame(&ids, None, false, None)(&mut presenter).unwrap();
        let mut display = serde_json::from_str(frame.displays["n"].get()).unwrap();
        complete(&mut display, &frame);
        serde_json::from_value::<Vec<(usize, f32)>>(display["widgets"][0]["entryStops"].take())
            .unwrap()
    };
    for text in ["67.25", "67.250", "-1.02e-7", "1e+20"] {
        let stops = positions(text, true);
        assert_eq!(stops, positions(text, false));
        assert!(stops.iter().map(|&(index, _)| index).eq(0..=text.len()));
        assert!(stops.windows(2).all(|pair| pair[0].1 < pair[1].1));
    }
}

#[tokio::test]
async fn coordinate_drafts_stay_on_the_selected_axis_and_leave_the_graph_alone() {
    let mut engine = editor();
    engine
        .register("keyframes", common::library_node("keyframes"))
        .await
        .unwrap();
    let mut live = engine.live(&single("keyframes")).unwrap();
    let ids = ["n".into()];
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut render = |draft: Option<(&str, &str, bool)>, selection| {
        presenter.entry_selection = selection;
        presenter.entry = draft.map(|(path, text, selected)| gemma::NumberEntry {
            node: "n".into(),
            key: "keys".into(),
            path: path.into(),
            text: text.into(),
            selected,
        });
        let frame = live.prepare_frame(&ids, None, false, None)(&mut presenter).unwrap();
        let mut display = serde_json::from_str(frame.displays["n"].get()).unwrap();
        complete(&mut display, &frame);
        let lcd = &display["widgets"][0]["children"];
        let fields = &lcd[2]["children"];
        assert_eq!(fields[1]["inlineEntry"], true);
        assert_eq!(fields[2]["inlineEntry"], true);
        [
            lcd[1].clone(),
            fields[1]["face"].clone(),
            fields[2]["face"].clone(),
        ]
    };
    let mut show = |draft| render(draft, None);
    let idle = show(None);
    let selected = show(Some(("/1/at", "1", true)));
    assert_ne!(selected[1], idle[1]);
    assert_eq!(selected[2], idle[2]);
    let x = show(Some(("/1/at", "0.", false)));
    assert_ne!(x[1], selected[1]);
    assert_eq!(x[2], idle[2]);
    let y = show(Some(("/1/value", "0.", false)));
    assert_eq!(y[0], idle[0]);
    assert_eq!(y[1], idle[1]);
    assert_ne!(y[2], idle[2]);
    assert_ne!(y[2], show(Some(("/1/value", "0.0", false)))[2]);
    assert_eq!(show(Some(("/0/value", "-", false))), idle);
    assert_eq!(show(None), idle);
    let draft = Some(("/1/at", "0.75", false));
    let start = render(draft, Some([0, 0]));
    let end = render(draft, Some([4, 4]));
    let part = render(draft, Some([2, 4]));
    assert_ne!(start[1], end[1]);
    assert_ne!(part[1], end[1]);
    assert_eq!(part[0], idle[0]);
    assert_eq!(part[2], idle[2]);
    assert_eq!(start, render(draft, Some([0, 0])));
}

#[tokio::test]
async fn typing_on_a_paused_alarm_previews_the_digits_without_resetting_the_bell() {
    let mut engine = editor();
    engine
        .register("alarm", common::library_node("alarm"))
        .await
        .unwrap();
    let mut graph: Graph = serde_json::from_value(json!({"nodes":[
        {"id":"n","kind":"alarm"},
        {"id":"other","kind":"alarm","config":{"time":1.025}}
    ]}))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    let ids = ["n".into(), "other".into()];
    for pressed in [true, false] {
        for node in &mut graph.nodes {
            node.config.insert("startPressed".into(), pressed.into());
        }
        live.update(&graph).unwrap();
        live.refresh_at(&ids, Duration::ZERO).unwrap();
    }
    live.refresh_at(&ids, Duration::from_millis(1050)).unwrap();
    let mut presenter = gemma::Presenter::default();
    let mut show = |draft: Option<(&str, bool)>| {
        presenter.entry = draft.map(|(text, selected)| gemma::NumberEntry {
            node: "n".into(),
            key: "time".into(),
            path: String::new(),
            text: text.into(),
            selected,
        });
        let frame = live.prepare_frame(&ids, None, false, None)(&mut presenter).unwrap();
        let commands = |id: &str| {
            let mut display = serde_json::from_str(frame.displays[id].get()).unwrap();
            complete(&mut display, &frame);
            let alarm = &display["widgets"][0]["widget"]["widget"];
            assert_eq!(alarm["inlineEntry"], true);
            alarm["face"]["commands"].as_array().unwrap().clone()
        };
        (commands("n"), commands("other"))
    };
    let idle = show(None);
    let selected = show(Some(("00:00:01.000", true)));
    assert!(selected.0.starts_with(&idle.0) && selected.0 != idle.0);
    let partial = show(Some(("1:", false)));
    let seconds = show(Some(("1:30", false)));
    assert_ne!(partial.0, seconds.0);
    assert_eq!(partial, show(Some(("1:", false))));
    assert_eq!(seconds.1, idle.1);

    let typed = show(Some(("00:00:01.025", false)));
    assert!(typed.0.starts_with(&idle.1));
    assert_eq!(typed.1, idle.1);
    assert_ne!(show(Some(("100", false))), show(Some(("1:40", false))));
    assert_ne!(show(Some(("100", false))), show(Some(("100s", false))));
    assert_ne!(show(Some(("1.5", false))), show(Some(("1.50", false))));
    let mut drafts = Vec::new();
    for token in ["1", "1s", "1m", "1mi", "1min", "1ms", "1h", "1d"] {
        let draft = show(Some((token, false)));
        assert!(!drafts.contains(&draft), "{token}");
        drafts.push(draft);
    }
    assert_eq!(idle, show(None));
    assert_eq!(live.interfaces()["n"].config["time"], 1);
    assert_eq!(live.results()["n"]["value"], true);
}

#[tokio::test]
async fn duration_edits_round_trip_and_follow_the_displayed_unit() {
    let mut engine = editor();
    engine
        .register(
            "timer",
            r#"export default {
        config:{time:1},display:[ui.number("time",{profile:"duration",min:0.001})]
    }"#,
        )
        .await
        .unwrap();
    let mut graph = single("timer");
    let mut live = engine.live(&graph).unwrap();
    for (ms, unit, step) in [
        (999., "ms", 1.),
        (1000., "s", 100.),
        (1500., "s", 100.),
        (59999., "s", 100.),
        (60000., "min", 6000.),
        (90000., "min", 6000.),
        (3599999., "min", 6000.),
        (3600000., "h", 360000.),
        (86399999., "h", 360000.),
        (86400000., "d", 8640000.),
        (86400001., "d", 8640000.),
    ] {
        graph.nodes[0]
            .config
            .insert("time".into(), json!(ms / 1000.));
        live.update(&graph).unwrap();
        let frame = live.render(&["n".into()]).unwrap();
        let field = &frame.displays["n"]["widgets"][0];
        assert_eq!(field["unit"], unit, "{field}");
        let mut edit = |gesture: Value| {
            live.ui_action(
                "n",
                "$gemma.number",
                &json!({
                    "binding":"time","profile":"duration","min":0.001,"gesture":gesture
                }),
            )
            .unwrap()["time"]
                .as_f64()
                .map(|n| (n * 1e9).round() / 1e6)
                .unwrap()
        };
        assert_eq!(edit(json!({"kind":"parse","text":field["editText"]})), ms);
        for (text, expected) in [
            ("1ms", 1.),
            ("2s", 2000.),
            ("1.5m", 90000.),
            ("1 min", 60000.),
            ("2 M", 120000.),
            ("0.5h", 1800000.),
            ("1d", 86400000.),
        ] {
            assert_eq!(
                edit(json!({"kind":"parse","text":text})),
                expected,
                "{text} in {unit}"
            );
        }
        assert_eq!(edit(json!({"kind":"step","direction":1})), ms + step);
        if ms == 90_000. {
            assert_eq!(field["formatted"], "1.5");
            assert_eq!(edit(json!({"kind":"parse","text":"1.25 s"})), 1250.);
            assert_eq!(edit(json!({"kind":"parse","text":"0 ms"})), 1.);
            assert_eq!(edit(json!({"kind":"parse","text":"3.7 ms"})), 3.7);
            for (fine, expected) in [(false, 102_000.), (true, 91_200.)] {
                assert_eq!(
                    edit(json!({"kind":"scrub","initial":ms / 1000.,"pixels":20.0003,"fine":fine})),
                    expected
                );
            }
        }
    }
}

#[tokio::test]
async fn calibrated_scrubs_drop_pointer_noise_and_keep_fractions() {
    let mut engine = editor();
    engine
        .register("n", "export default { config:{x:3} }")
        .await
        .unwrap();
    let mut live = engine.live(&single("n")).unwrap();
    let third = 1. / 3.;
    for (profile, initial, pixels, fine, expected) in [
        ("default", 3., 40.0006, false, 4.),
        ("default", 3., -40.0006, false, 2.),
        ("default", 3., 40.0006, true, 3.1),
        ("default", 0.7, 4., false, 0.8),
        ("percentage", 0.5, 40.0006, false, 0.6),
        ("percentage", 1., 40.0006, false, 1.1),
        ("percentage", 16., 40.0006, false, 18.),
        ("duration", 0.003, 40.0006, false, 0.008),
        ("default", 3., 40.5, false, 4.0125),
        ("default", 3., 0.25, false, 3.0063),
        ("default", third, 40.0006, false, third + 1.),
        ("default", third, 0.0006, false, third),
        ("default", 980., 40.0006, false, 1180.),
    ] {
        let edit = json!({
            "binding":"x", "profile":profile,
            "gesture":{"kind":"scrub","initial":initial,"pixels":pixels,"fine":fine}
        });
        assert_eq!(
            live.ui_action("n", "$gemma.number", &edit).unwrap()["x"].as_f64(),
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
        config:{level:2},display:()=>[ui.number("level",{profile:"gain"}),ui.component("Gain")]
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
            step: (n,d) => n+d*{factor},
            scrub: (n,px,fine) => n+px*{factor}/(fine?10:1)
          }};
          components.Gain = (_, context) => instruments.numberFace(context, "level",
            {{ format:"gain", height:80, header:10 * {factor} }},
            (p, {{text, unit, center, color}}) => p.text(p.width / 2, center, text + unit, color));"#,
            embedded_ui()
        );
        live.install_ui(&source).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let field = &frame.displays["n"]["widgets"][0];
        assert_eq!(field["formatted"], (2 * factor).to_string(), "{field}");
        let dial = &frame.displays["n"]["widgets"][1];
        let reading = &dial["face"]["commands"][0];
        assert_eq!(reading["text"], format!("{}db", 2 * factor));
        assert_eq!(reading["y"], 40 + 5 * factor);
        assert_eq!(dial["editText"], field["editText"]);
        let mut edit = |gesture: Value| {
            live.ui_action(
                "n",
                "$gemma.number",
                &json!({
                    "binding":"level","profile":"gain","gesture":gesture
                }),
            )
        };
        assert_eq!(
            edit(json!({"kind":"parse","text":"30"})).unwrap()["level"],
            30 / factor
        );
        assert_eq!(
            edit(json!({"kind":"step","direction":-1})).unwrap()["level"],
            2 - factor
        );
        assert_eq!(
            edit(json!({"kind":"scrub","initial":8,"pixels":20,"fine":true})).unwrap()["level"],
            8 + 2 * factor
        );
        assert!(edit(json!({"kind":"parse","text":"bad"})).is_err());
    }
}

#[tokio::test]
async fn numeric_readouts_hold_the_decimal_and_unit_across_carries() {
    let mut engine = editor();
    engine
        .register(
            "meter",
            r#"export default {
        config:{level:0}, display({config}) {
          return [84, 144].map(width => instruments.readout(config.level, {
            width, inset:6, unit:"s", size:16
          }));
        }
    }"#,
        )
        .await
        .unwrap();
    let mut graph = single("meter");
    let mut live = engine.live(&graph).unwrap();
    let mut positions = [None, None];
    for (n, expected) in [
        (9.999, "9.999"),
        (10.0, "10.000"),
        (-0.125, "-0.125"),
        (0.0, "0.000"),
    ] {
        graph.nodes[0].config.insert("level".into(), json!(n));
        live.update(&graph).unwrap();
        let frame = live.render(&["n".into()]).unwrap();
        let display = &frame.displays["n"];
        for (i, saved) in positions.iter_mut().enumerate() {
            let commands = display["widgets"][i]["root"]["canvas"]["commands"]
                .as_array()
                .expect("numeric canvas");
            let mut glyphs: Vec<_> = commands.iter().filter(|cmd| cmd["op"] == "text").collect();
            glyphs.sort_by(|a, b| a["x"].as_f64().partial_cmp(&b["x"].as_f64()).unwrap());
            let text: String = glyphs
                .iter()
                .map(|cmd| cmd["text"].as_str().unwrap())
                .collect();
            assert_eq!(text, format!("{expected}s"));
            let right: Vec<_> = glyphs
                .iter()
                .rev()
                .take(5)
                .map(|g| (&g["x"], &g["y"], &g["size"]))
                .collect();
            let coords = json!(right);
            assert_eq!(saved.get_or_insert(coords.clone()), &coords);
        }
    }
}

#[tokio::test]
async fn a_missing_reading_keeps_the_whole_dash_inside_the_register() {
    let mut engine = editor();
    engine
        .register(
            "meter",
            r#"export default {
              display: () => ["end", "center"].map(align =>
                instruments.readout(null, { width: 84, inset: 6, align, unit: "s" }))
            }"#,
        )
        .await
        .unwrap();
    let mut live = engine.live(&single("meter")).unwrap();
    let frame = live.render(&["n".into()]).unwrap();
    for (i, center) in [false, true].into_iter().enumerate() {
        let drawing = &frame.displays["n"]["widgets"][i]["root"]["canvas"];
        let mut text = drawing["commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["op"] == "text");
        let dash = text.next().unwrap();
        assert_eq!(dash["text"], "—");
        assert!(text.next().is_none(), "a missing sample has no unit");
        let x = dash["x"].as_f64().unwrap();
        let em = dash["size"].as_f64().unwrap();
        let left = x - match dash["align"].as_str().unwrap() {
            "middle" => em / 2.,
            "end" => em,
            _ => 0.,
        };
        assert!(left >= 6. && left + em <= 78.);
        if center {
            assert_eq!(left + em / 2., 42.);
        }
    }
}

#[tokio::test]
async fn number_profiles_preserve_edit_tokens_and_numeric_types() {
    let mut engine = editor();
    engine.register("fields", r#"export default {
      config:{level:1.2345678901234567,ratio:0.29,time:0.000001,count:32,big:1e120,tiny:-1e-110,items:[0.123456789,"123"]},
      display:[
        instruments.number("level"), instruments.number("ratio",{format:"percentage"}),
        instruments.number("time",{format:"duration"}), instruments.number("count",{format:"integer"}),
        ui.number("big"), ui.number("tiny"), ui.readout(ui.bind("level")),
        ui.item("items",{index:0}), ui.item("items",{index:1}), ui.readout(ui.bind("count"),{compact:true})
      ]
    }"#).await.unwrap();
    let mut live = engine.live(&single("fields")).unwrap();
    let frame = live.render(&["n".into()]).unwrap();
    let d = &frame.displays["n"];
    assert_eq!(d["error"], Value::Null, "{d}");
    let w = &d["widgets"];
    assert_eq!(w[0]["formatted"], "1.2346");
    assert_eq!(w[1]["editText"], "29");
    assert_eq!(w[1]["unit"], "%");
    assert_eq!(w[2]["formatted"], "0.001");
    assert_eq!(w[3]["type"], "integer");
    assert_eq!(w[4]["formatted"], "1.000e120");
    assert_eq!(w[5]["formatted"], "-1.000e-110");
    assert_eq!(w[6]["formatted"], "1.235");
    assert_eq!(w[7]["formatted"], "0.1235");
    assert!(w[8]["formatted"].is_null());
    assert_eq!(w[9]["formatted"], "32.000");
    for (i, value) in [1.2345678901234567, 0.29, 0.000001, 32., 1e120, -1e-110]
        .into_iter()
        .enumerate()
    {
        let key = w[i]["binding"].as_str().unwrap();
        let result = live
            .ui_action(
                "n",
                "$gemma.number",
                &json!({
                    "binding":key,"profile":w[i]["profile"],"integer":i==3,
                    "gesture":{"kind":"parse","text":w[i]["editText"]}
                }),
            )
            .unwrap();
        assert_eq!(result[key].as_f64(), Some(value));
    }
}

#[tokio::test]
async fn a_card_can_go_without_a_failed_picture_but_never_hides_an_error() {
    let ink = r#"export default {
        config: { torn: true }, outputs: { image: texture() },
        execute: ({ config }) => ({ image: createTexture({ width: 1, height: 1 }, () => {
            if (config.torn) throw Error("torn ink");
            return new Uint8Array([1, 2, 3, 4]);
        }) }),
    }"#;
    let card = |extra: &str, body: &str| {
        format!(
            r#"export default {{ {extra}
                config: {{ gain: 1 }}, inputs: {{ image: texture() }},
                display({{ ports }}) {{
                    const image = ports.image.value, tell = () => mediaError(image)?.split("\n")[0] ?? glance(image).data.join();
                    {body}
                }},
            }}"#
        )
    };
    let own = "createTexture({ width: 1, height: 1 }, () => { throw Error('own slip'); })";
    let cards = [
        ("body", "", "return [ui.text(tell()), ui.number('gain')];".into()),
        ("face", "", "return [ui.number('gain'), ui.fixed(60, 20, instruments.face(60, 20, p => { p.text(0, 9, tell(), '#ffffff', 9); }))];".into()),
        ("slip", "", "tell(); return [ui.text(nothing)];".into()),
        ("own", "", format!("return [ui.text(mediaError({own}))];")),
        ("unread", "pixels: false,", "return [ui.text(tell())];".into()),
    ];
    let mut engine = editor();
    engine.register("ink", ink).await.unwrap();
    for (kind, extra, body) in &cards {
        engine.register(kind, card(extra, body)).await.unwrap();
    }
    let execute = "export default { inputs: { image: texture() }, outputs: { n: number() },
        execute: ({ inputs }) => ({ n: mediaError(inputs.image) ? 1 : 0 }) }";
    engine.register("execute", execute).await.unwrap();
    let ids: Vec<String> = (cards.iter().map(|card| card.0))
        .chain(["execute"])
        .map(String::from)
        .collect();
    let graph = |torn: bool| -> Graph {
        let nodes = ids.iter().map(|id| json!({"id":id,"kind":id}));
        let ink = json!({"id":"ink","kind":"ink","config":{"torn":torn}});
        let wires = ids.iter().map(
            |id| json!({"from":{"node":"ink","port":"image"},"to":{"node":id,"port":"image"}}),
        );
        serde_json::from_value(json!({"nodes":nodes.chain([ink]).collect::<Vec<_>>(),"connections":wires.collect::<Vec<_>>()})).unwrap()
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
            for (id, error) in [
                ("slip", "nothing"),
                ("own", "own slip"),
                ("unread", "this node has pixels: false"),
            ] {
                let found = shown[id]["error"].as_str().unwrap_or_default();
                assert!(found.contains(error), "{id}: {}", shown[id]);
                assert_eq!(shown[id]["widgets"], json!([]), "{id}");
            }
            let here = live.displays(&["body".into()]).unwrap()["body"]["media_error"].clone();
            assert_eq!(here.to_string().contains("torn ink"), torn, "{here}");
            assert_eq!(!shown["slip"]["media_error"].is_null(), torn);
            assert!(shown["own"]["media_error"].is_null());
            let error = &frame.errors["execute"];
            assert!(error.contains("only a display can go on"), "{error}");
        }
    }
}
