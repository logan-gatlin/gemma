use crate::common::library_node;
use gemma::{Engine, Graph, Values};
use resvg::{tiny_skia, usvg};
use serde_json::{Value, json};
use std::{fs, path::Path};

const WEIGHTS: [(&str, u32); 3] = [("Regular", 400), ("Medium", 500), ("Bold", 700)];
const UNITS: [&str; 3] = ["Letters", "Words", "Lines"];

async fn library(kind: &str) -> Engine {
    let mut engine = Engine::new().unwrap();
    engine.register(kind, library_node(kind)).await.unwrap();
    engine
}

fn values(object: Value) -> Values {
    serde_json::from_value(object).unwrap()
}

fn run(engine: &mut Engine, kind: &str, config: Value, inputs: Value) -> Value {
    json!(
        engine
            .execute(kind, &values(config), &values(inputs))
            .unwrap()
    )
}

fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

fn each(elements: &Value, field: &str) -> Value {
    list(elements).iter().map(|e| e[field].clone()).collect()
}

fn same(a: &Value, b: &Value, tolerance: f64) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= tolerance
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, tolerance))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b, tolerance)))
        }
        _ => a == b,
    }
}

#[track_caller]
fn close(actual: &Value, expected: &Value, tolerance: f64) {
    assert!(
        same(actual, expected, tolerance),
        "got      {actual}\nexpected {expected}"
    );
}

fn reference(width: u32, height: u32, text: &str) -> usvg::Tree {
    let fonts = usvg::FontdbResolver::new(|| {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_fonts_dir("libraries/graphics/fonts");
        fonts
    });
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..Default::default()
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" font-family="Noto Sans" xml:space="preserve">{text}</svg>"#
    );
    usvg::Tree::from_str(&svg, &Default::default(), &resolvers).unwrap()
}

type Contour = Vec<[f64; 2]>;

fn corners(group: &usvg::Group, contours: &mut Vec<Contour>) {
    use tiny_skia::PathSegment::{Close, CubicTo, LineTo, MoveTo, QuadTo};
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => corners(group, contours),
            usvg::Node::Text(text) => corners(text.flattened(), contours),
            usvg::Node::Path(path) => {
                for segment in path.data().segments() {
                    let (MoveTo(p) | LineTo(p) | QuadTo(_, p) | CubicTo(_, _, p)) = segment else {
                        assert_eq!(segment, Close);
                        continue;
                    };
                    if let MoveTo(_) = segment {
                        contours.push(vec![]);
                    }
                    let point = [f64::from(p.x), -f64::from(p.y)];
                    let contour = contours.last_mut().unwrap();
                    if contour.first() != Some(&point) {
                        contour.push(point);
                    }
                }
            }
            usvg::Node::Image(_) => panic!("a font with pictures"),
        }
    }
}

fn agree(mine: &Contour, theirs: &Contour) -> bool {
    let n = mine.len();
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01;
    n == theirs.len() && (0..n).any(|k| (0..n).all(|i| near(mine[i], theirs[(k + n - i) % n])))
}

#[tokio::test]
async fn letters_stand_where_another_shaper_puts_them() {
    let mut engine = library("text-layout").await;
    for (weight, bold) in WEIGHTS {
        for (tracking, text) in [
            (0, "AVATAR, To. Wave “Ty” 10:45 — LT, PA.  Yes"),
            (0, "Grüße, Čeština, İstanbul, naïve, Þór, Øl"),
            (0, "Καλημέρα κόσμε, Αὔριο, ΑΥΤΟΣ"),
            (0, "Съешь ещё булок, ГУДОК, Їжак"),
            (0, "Ẹ̀kọ́ x̣́ T̃o q̌ ǖ́ Z̵"),
            (75, "AVATAR, To. Ẹ̀kọ́ x̣́"),
        ] {
            let spacing = f64::from(tracking) / 10.;
            let tree = reference(
                3000,
                200,
                &format!(
                    r#"<text font-size="100" font-weight="{bold}" letter-spacing="{spacing}">{text}</text>"#
                ),
            );
            let mut theirs = vec![];
            corners(tree.root(), &mut theirs);
            let config = json!({"weight":weight,"size":100,"align":"Left","position":[0, 35.7],"tracking":tracking});
            let out = run(&mut engine, "text-layout", config, json!({"text":text}));
            let mine: Vec<Contour> = list(&out["path"]["contours"])
                .iter()
                .map(|contour| {
                    let knots: Vec<Vec<f64>> =
                        serde_json::from_value(contour["knots"].clone()).unwrap();
                    knots.iter().map(|knot| [knot[0], knot[1]]).collect()
                })
                .collect();
            assert!(mine.len() > 20);
            assert_eq!(mine.len(), theirs.len(), "{weight} {text}");
            for (i, (mine, theirs)) in mine.iter().zip(&theirs).enumerate() {
                assert!(
                    agree(mine, theirs),
                    "{weight} {text}: contour {i} is {mine:?} and not {theirs:?}"
                );
            }
        }
    }
}

fn graph(nodes: Value, wires: &[(&str, &str, &str, &str)]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|&(a, out, b, input)| {
            json!({"from": {"node":a, "port":out}, "to": {"node":b, "port":input}})
        })
        .collect();
    serde_json::from_value(json!({"nodes":nodes,"connections":wires})).unwrap()
}

#[tokio::test]
async fn spacing_and_baselines_come_from_the_font() {
    let mut engine = library("text-layout").await;
    let mut places = |config: Value, text: &str| {
        let mut settings = json!({"size":1000,"align":"Left"});
        for (key, value) in config.as_object().unwrap() {
            settings[key] = value.clone();
        }
        let out = run(&mut engine, "text-layout", settings, json!({"text":text}));
        each(&out["textPieces"], "position")
    };
    let none = json!({});
    close(
        &places(none.clone(), "AV"),
        &json!([[319.5, -357], [899, -357]]),
        1e-6,
    );
    close(
        &places(none.clone(), "To"),
        &json!([[278, -357], [788.5, -357]]),
        1e-6,
    );
    close(
        &places(json!({"unit":"Words"}), "AV To"),
        &json!([[599.5, -357], [2004.5, -357]]),
        1e-6,
    );
    for (align, x) in [("Left", 370.5), ("Center", 0.), ("Right", -370.5)] {
        let config = json!({"align":align,"position":[100, 2000]});
        for text in ["H", "H  ", "H\t"] {
            close(
                &places(config.clone(), text),
                &json!([[100. + x, 1643]]),
                1e-6,
            );
        }
        let indented = places(config, "  H\nH");
        let shift = indented[0][0].as_f64().unwrap() - indented[1][0].as_f64().unwrap();
        let expected = match align {
            "Left" => 520.,
            "Center" => 260.,
            _ => 0.,
        };
        assert!((shift - expected).abs() < 1e-6, "{align}: {shift}");
    }
    for (leading, lines) in [
        (1.5, [1143, -357, -1857]),
        (0., [-357, -357, -357]),
        (-1., [-1357, -357, 643]),
    ] {
        let config = json!({"leading":leading,"align":"Center"});
        let expected = json!(lines.map(|y| [0, y]));
        close(&places(config.clone(), "H\nH\nH"), &expected, 1e-6);
        let blank = json!([[0, lines[0]], [0, lines[2]]]);
        close(&places(config, "H\n \nH"), &blank, 1e-6);
    }
    close(
        &places(json!({"tracking":100}), "AV H"),
        &json!([[319.5, -357], [999, -357], [2129.5, -357]]),
        1e-6,
    );
    close(
        &places(json!({"tracking":100,"align":"Right"}), "HH"),
        &json!([[-1211.5, -357], [-370.5, -357]]),
        1e-6,
    );
    let small = places(json!({"size":100,"tracking":50}), "Wave\nTo");
    let large = places(json!({"tracking":50}), "Wave\nTo");
    for (small, large) in list(&small).iter().zip(list(&large)) {
        let grown = json!([0, 1].map(|i| 10. * small[i].as_f64().unwrap()));
        close(&grown, large, 1e-4);
    }
    for size in [0, -80] {
        assert_eq!(
            places(json!({"size":size,"position":[5, 6]}), "AV"),
            json!([[5, 6], [5, 6]])
        );
    }
}

#[tokio::test]
async fn a_text_comes_apart_into_letters_words_and_lines() {
    let mut engine = library("text-layout").await;
    let text = "Two  words,\n\n\tone\u{a0}more line ";
    let mut cut = |unit: &str| {
        let out = run(
            &mut engine,
            "text-layout",
            json!({"unit":unit}),
            json!({"text":text}),
        );
        (
            out["textPieces"].clone(),
            out["drawing"].clone(),
            out["path"].clone(),
        )
    };
    let (letters, drawing, path) = cut("Letters");
    let characters: String = list(&letters)
        .iter()
        .map(|e| e["text"].as_str().unwrap())
        .collect();
    assert_eq!(characters, "Twowords,onemoreline");
    for (i, letter) in list(&letters).iter().enumerate() {
        assert_eq!(letter["order"], i);
        close(&letter["index"], &json!(i as f64 / 19.), 1e-12);
        assert_eq!(letter["characters"], json!([i, i]));
        assert_eq!(letter["words"][0], letter["words"][1]);
        let line = usize::from(i >= 9);
        assert_eq!(letter["lines"], json!([line, line]));
    }
    assert_eq!(letters[2]["id"], "o#0");
    assert_eq!(letters[4]["id"], "o#1");
    assert_eq!(letters[9]["id"], "o#2");

    let (words, ..) = cut("Words");
    assert_eq!(
        each(&words, "text"),
        json!(["Two", "words,", "one\u{a0}more", "line"])
    );
    assert_eq!(
        each(&words, "characters"),
        json!([[0, 2], [3, 8], [9, 15], [16, 19]])
    );
    assert_eq!(
        each(&words, "words"),
        json!([[0, 0], [1, 1], [2, 2], [3, 3]])
    );
    assert_eq!(
        each(&words, "lines"),
        json!([[0, 0], [0, 0], [1, 1], [1, 1]])
    );
    let (lines, ..) = cut("Lines");
    assert_eq!(
        each(&lines, "text"),
        json!(["Two  words,", "one\u{a0}more line"])
    );
    assert_eq!(each(&lines, "characters"), json!([[0, 8], [9, 19]]));
    assert_eq!(each(&lines, "words"), json!([[0, 1], [2, 3]]));
    assert_eq!(each(&lines, "index"), json!([0, 1]));
    assert_eq!(cut("Lines").0[0]["order"], 0);

    for unit in UNITS {
        let (pieces, same_drawing, same_path) = cut(unit);
        close(&same_drawing, &drawing, 3e-6);
        close(&same_path, &path, 3e-6);
        for piece in list(&pieces) {
            let first = piece["characters"][0].as_u64().unwrap() as usize;
            close(&piece["position"][1], &letters[first]["position"][1], 0.);
        }
    }
    assert_eq!(list(&drawing["layers"]).len(), 1);
    assert_eq!(drawing["layers"][0]["path"], path);
    assert_eq!(drawing["layers"][0]["fill"], json!([0, 0, 0, 1]));
}

#[tokio::test]
async fn a_changed_text_is_set_as_if_it_were_new() {
    let mut engine = library("text-layout").await;
    engine
        .register("source", "export default { config: { text: '' }, outputs: { text: string() }, execute: ({ config }) => config }")
        .await
        .unwrap();
    let texts = [
        "One\ntwo o",
        "One\ntwo",
        "Onee\ntwo",
        "\nOnee\ntwo",
        "One\ntwo two\ntwo",
    ];
    let expected =
        texts.map(|text| run(&mut engine, "text-layout", json!({}), json!({"text":text})));
    let mut graph: Graph = serde_json::from_value(json!({
        "nodes": [{"id":"source","kind":"source"}, {"id":"set","kind":"text-layout"}],
        "connections": [{"from":{"node":"source","port":"text"},"to":{"node":"set","port":"text"}}]
    }))
    .unwrap();
    let mut live = engine.live(&graph).unwrap();
    for (text, expected) in texts.iter().zip(expected) {
        graph.nodes[0].config.insert("text".into(), json!(text));
        live.update(&graph).unwrap();
        live.refresh(&["set".into()]).unwrap();
        assert_eq!(json!(live.results()["set"]), expected, "{text}");
    }
}

#[tokio::test]
async fn a_character_is_what_a_reader_sees_as_one() {
    let mut engine = library("text-layout").await;
    let mut set = |text: &str| run(&mut engine, "text-layout", json!({}), json!({"text":text}));
    let texts = |out: &Value| each(&out["textPieces"], "text");
    let [one, two] = ["Caf\u{e9}", "Cafe\u{301}"].map(&mut set);
    assert_eq!(texts(&two), json!(["C", "a", "f", "e\u{301}"]));
    assert_eq!(one["drawing"], two["drawing"]);
    assert_eq!(
        texts(&set("x\u{323}\u{301}y")),
        json!(["x\u{323}\u{301}", "y"])
    );
    let boxes = set("👨‍👩‍👧🇫🇷字한");
    assert_eq!(texts(&boxes), json!(["👨‍👩‍👧", "🇫🇷", "字", "한"]));
    let drawings = each(&boxes["textPieces"], "drawing");
    for drawing in list(&drawings) {
        assert_eq!(*drawing, drawings[0]);
        assert_eq!(list(&drawing["layers"][0]["path"]["contours"]).len(), 2);
    }
    for ending in [
        "\n", "\r\n", "\r", "\u{b}", "\u{c}", "\u{85}", "\u{2028}", "\u{2029}",
    ] {
        assert_eq!(
            set(&format!("a{ending}b"))["drawing"],
            set("a\nb")["drawing"]
        );
    }
    let plain = set("AV");
    for hidden in [
        "\u{200b}", "\u{ad}", "\u{feff}", "\u{2060}", "\u{200d}", "\u{0}", "\u{7}",
    ] {
        let with = set(&format!("A{hidden}V{hidden}"));
        assert_eq!(with["drawing"], plain["drawing"], "{hidden:?}");
        assert_eq!(list(&with["textPieces"]).len(), 2);
    }
    let wide = set("a\u{3000}b");
    assert_eq!(texts(&wide), json!(["a", "b"]));
    let gap = |out: &Value| {
        let at = |i: usize| out["textPieces"][i]["position"][0].as_f64().unwrap();
        at(1) - at(0)
    };
    assert!((gap(&wide) - gap(&set("ab")) - 160.).abs() < 1e-6);
    let words = run(
        &mut engine,
        "text-layout",
        json!({"unit":"Words"}),
        json!({"text":"Καλημέρα κόσμε\u{2003}Съешь\u{2009}ещё, нет\u{202f}!"}),
    );
    assert_eq!(
        texts(&words),
        json!(["Καλημέρα", "κόσμε", "Съешь", "ещё,", "нет\u{202f}!"])
    );
}

#[tokio::test]
async fn a_text_without_ink_has_no_elements_and_a_missing_one_no_result() {
    let mut engine = library("text-layout").await;
    let blank = json!({"drawing":{"layers":[]},"path":{"contours":[]},"textPieces":[]});
    for text in ["", " ", " \n\t\n", "\u{200b}", "\r\n"] {
        for unit in UNITS {
            let config = json!({"unit":unit});
            let out = run(&mut engine, "text-layout", config, json!({"text":text}));
            assert_eq!(out, blank, "{text:?}");
        }
    }
    let nothing = json!({"drawing":null,"path":null,"textPieces":null});
    for key in ["text", "position", "size", "leading", "tracking", "color"] {
        let mut inputs = json!({"text":"Hi"});
        inputs[key] = Value::Null;
        let out = run(&mut engine, "text-layout", json!({}), inputs);
        assert_eq!(out, nothing, "{key}");
    }
}

#[tokio::test]
async fn a_range_picks_letters_words_or_lines() {
    let mut engine = library("pick-text").await;
    let pieces = format!(
        "import {{ cut, typeset }} from '{}/libraries/graphics/index.js';
        export default {{ config: {{ unit: '' }}, outputs: {{ pieces: any() }}, execute({{ config: {{ unit }} }}) {{
            const settings = {{ position: [0, 0], size: 100, leading: 1, tracking: 0, align: 'Left', weight: 'Regular' }};
            return {{ pieces: cut(typeset({{ text: 'one two\\nthree', ...settings }}), unit, [0, 0, 0, 1]) }};
        }} }}",
        env!("CARGO_MANIFEST_DIR")
    );
    engine.register("pieces", pieces).await.unwrap();
    let mut cut =
        |unit: &str| run(&mut engine, "pieces", json!({"unit":unit}), json!({}))["pieces"].clone();
    let [letters, words, lines] = UNITS.map(&mut cut);
    let mut pick = |elements: &Value, by: &str, first: f64, count: f64| {
        let config = json!({"by":by,"first":first,"count":count});
        let out = run(
            &mut engine,
            "pick-text",
            config,
            json!({"textPieces":elements}),
        );
        let [picked, rest] = ["pickedPieces", "restPieces"].map(|port| each(&out[port], "order"));
        assert_eq!(
            list(&picked).len() + list(&rest).len(),
            list(elements).len()
        );
        assert!(
            list(&rest)
                .iter()
                .all(|order| !list(&picked).contains(order))
        );
        picked
    };
    for (by, first, count, expected) in [
        ("Letters", 1., 3., json!([1, 2, 3])),
        ("Letters", 10., 5., json!([10])),
        ("Letters", -2., 3., json!([0])),
        ("Letters", 1.9, 1.9, json!([1])),
        ("Words", 1., 1., json!([3, 4, 5])),
        ("Words", 1., 2., json!([3, 4, 5, 6, 7, 8, 9, 10])),
        ("Lines", 0., 1., json!([0, 1, 2, 3, 4, 5])),
        ("Lines", 2., 1., json!([])),
        ("Words", 0., 0., json!([])),
        ("Words", 0., -2., json!([])),
    ] {
        let picked = pick(&letters, by, first, count);
        assert_eq!(picked, expected, "{by} {first} {count}");
    }
    assert_eq!(pick(&words, "Letters", 4., 3.), json!([1, 2]));
    assert_eq!(pick(&words, "Lines", 0., 1.), json!([0, 1]));
    assert_eq!(pick(&lines, "Words", 1., 1.), json!([0]));
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() == "node_modules" {
            continue;
        }
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

#[tokio::test]
async fn the_library_takes_its_fonts_along() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let package = folder.path().canonicalize().unwrap().join("graphics");
    copy(Path::new("libraries/graphics"), &package);
    fs::remove_file(package.join("fonts/NotoSans-Bold.ttf")).unwrap();
    let mut engine = library("text-layout").await;
    let source = format!(
        "export {{ default }} from {:?};",
        package.join("text-layout.js")
    );
    engine.register("copy", source).await.unwrap();
    let mut set = |kind: &str, weight: &str| {
        let config = values(json!({"weight":weight}));
        let inputs = values(json!({"text":"Same everywhere, ΑΥΤΟΣ → ё"}));
        engine.execute(kind, &config, &inputs)
    };
    for weight in ["Regular", "Medium"] {
        assert_eq!(
            set("copy", weight).unwrap(),
            set("text-layout", weight).unwrap()
        );
    }
    let error = set("copy", "Bold").unwrap_err().to_string();
    assert!(
        error.contains("graphics/fonts/NotoSans-Bold.ttf"),
        "{error}"
    );
    set("text-layout", "Bold").unwrap();
}

#[test]
fn a_custom_node_can_reposition_and_assemble_text_elements() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let folder = folder.path().canonicalize().unwrap();
    let package = folder.join("node_modules/@gemma/graphics");
    copy(Path::new("libraries/graphics"), &package);
    let mut engine = Engine::in_project(&folder, include_str!("../src/prelude.js"), None).unwrap();
    let made = r#"import { assemble, cut, font, joined, silhouette, typeset } from "@gemma/graphics";
        export default {
            outputs: { same: any(), places: any(), rows: any(), font: any() },
            execute() {
                const layout = typeset({ text: "AV\n\tH", position: [0, 0], size: 1000, leading: 1, tracking: 0, align: "Left", weight: "Regular" });
                const elements = cut(layout, "Letters", [0, 0, 0, 1]), face = font("Regular"), H = face.glyph("H");
                return {
                    same: { drawing: { layers: [{ path: joined(assemble(elements).layers[0].path), fill: [0, 0, 0, 1] }] }, path: silhouette(elements), textPieces: elements },
                    places: layout.letters.map(({ x, y, width }) => [x, y, width]),
                    rows: layout.rows.map(({ y, left, right }) => [y, left, right]),
                    font: [face.em, face.capHeight, face.width(H), face.outline(H).contours.length],
                };
            },
        };"#;
    engine.register_at("made", made, None).unwrap();
    let float = include_str!("fixtures/float.js");
    engine.register_at("float", float, None).unwrap();
    let source = format!(
        "export {{ default }} from {:?};",
        package.join("text-layout.js")
    );
    engine.register_at("text-layout", &source, None).unwrap();
    engine
        .register_at("fixed", &library_node("fixed"), None)
        .unwrap();
    let graph = graph(
        json!([
            {"id":"made","kind":"made"},
            {"id":"text","kind":"fixed","config":{"value":"AV\n\tH"}},
            {"id":"layout","kind":"text-layout","config":{"size":1000,"leading":1,"align":"Left"}},
            {"id":"float","kind":"float","config":{"phase":0.5}}
        ]),
        &[
            ("text", "value", "layout", "text"),
            ("layout", "textPieces", "float", "elements"),
        ],
    );
    let out = engine.compile(&graph).unwrap().run().unwrap();
    for port in ["drawing", "path", "textPieces"] {
        assert_eq!(out["made"]["same"][port], out["layout"][port], "{port}");
    }
    let places = json!([[0, 143, 639], [599, 143, 600], [1040, -857, 741]]);
    close(&out["made"]["places"], &places, 1e-6);
    let rows = json!([[143, 0, 1199], [-857, 0, 1781]]);
    close(&out["made"]["rows"], &rows, 1e-6);
    assert_eq!(out["made"]["font"], json!([1000, 714, 741, 1]));
    for (i, element) in list(&out["layout"]["textPieces"]).iter().enumerate() {
        let [x, y] = [0, 1].map(|axis| element["position"][axis].as_f64().unwrap());
        let floating = json!([x, y + 20. * (0.5 + x / 100.).sin()]);
        close(&out["float"]["elements"][i]["position"], &floating, 1e-9);
    }
}

#[tokio::test]
async fn settings_outside_their_choices_are_refused() {
    let mut engine = library("text-layout").await;
    for (key, wrong) in [
        ("weight", json!("Black")),
        ("align", json!("Justify")),
        ("unit", json!("Glyphs")),
        ("square", json!(0)),
    ] {
        let config = values(json!({(key):wrong}));
        let error = engine
            .execute("text-layout", &config, &values(json!({"text":"Hi"})))
            .unwrap_err()
            .to_string();
        assert!(error.to_lowercase().contains(key), "{key}: {error}");
    }
}
