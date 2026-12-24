mod common;

use common::library_node;
use gemma::{Engine, Graph, LiveGraph, MediaBuffer, Values};
use resvg::{tiny_skia, usvg};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

const WEIGHTS: [(&str, u32); 3] = [("Regular", 400), ("Medium", 500), ("Bold", 700)];
const UNITS: [&str; 3] = ["Characters", "Words", "Lines"];

async fn library(kinds: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for kind in kinds {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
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
    let mut engine = library(&["text-layout"]).await;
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

fn bytes(live: &mut LiveGraph, node: &str) -> Vec<u8> {
    match live.read_buffer(node, "image", None).unwrap() {
        MediaBuffer::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

fn premultiplied(pixels: &[u8]) -> Vec<u8> {
    let shade = |n: u8, alpha: u8| (f64::from(n) * f64::from(alpha) / 255.).round() as u8;
    let (pixels, _) = pixels.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| [shade(r, a), shade(g, a), shade(b, a), a])
        .collect()
}

fn fine(tree: &usvg::Tree, width: usize, height: usize) -> Vec<u8> {
    let mut large = tiny_skia::Pixmap::new(8 * width as u32, 8 * height as u32).unwrap();
    let scale = tiny_skia::Transform::from_scale(8., 8.);
    resvg::render(tree, scale, &mut large.as_mut());
    let mut sums = vec![0u32; 4 * width * height];
    for (i, n) in large.data().iter().enumerate() {
        let (x, y) = (i / 4 % (8 * width) / 8, i / 4 / (8 * width) / 8);
        sums[4 * (y * width + x) + i % 4] += u32::from(*n);
    }
    sums.iter().map(|n| ((n + 32) / 64) as u8).collect()
}

#[tokio::test]
async fn a_cel_shows_the_text_like_another_renderer() {
    let wires = [
        ("text", "text", "layout", "text"),
        ("layout", "drawing", "cel", "drawing0"),
    ];
    for (unit, (weight, bold)) in UNITS.into_iter().zip(WEIGHTS) {
        let engine = library(&["text", "text-layout", "cel"]).await;
        let graph = graph(
            json!([
                {"id":"text","kind":"text","config":{"text":"Wave, To Åse\nΤύπος Гудок"}},
                {"id":"layout","kind":"text-layout","config":{"size":80,"leading":1.5,"position":[10, -20],"weight":weight,"unit":unit}},
                {"id":"cel","kind":"cel","config":{"width":640,"height":360}}
            ]),
            &wires,
        );
        let mut live = engine.live(&graph).unwrap();
        live.refresh(&["cel".into()]).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        let mine = premultiplied(&bytes(&mut live, "cel"));

        let below = (120. - 0.714 * 80.) / 2.;
        let [first, second] = [200. - below, 320. - below];
        let tree = reference(
            640,
            360,
            &format!(
                r#"<text font-size="80" font-weight="{bold}" text-anchor="middle"><tspan x="330" y="{first}">Wave, To Åse</tspan><tspan x="330" y="{second}">Τύπος Гудок</tspan></text>"#
            ),
        );
        let theirs = fine(&tree, 640, 360);
        let off = mine.iter().zip(&theirs).map(|(a, b)| a.abs_diff(*b));
        let (sum, most) = off.fold((0, 0), |(sum, most), n| (sum + u32::from(n), most.max(n)));
        let mean = f64::from(sum) / mine.len() as f64;
        let ink = mine.iter().filter(|n| **n > 0).count();
        println!("{weight}: mean {mean}, most {most}, ink {ink}");
        assert!(ink > 15_000, "{weight} has {ink}");
        assert!(
            mean < 0.05 && most < 16,
            "{weight}: mean {mean}, most {most}"
        );
    }
}

#[tokio::test]
async fn spacing_and_baselines_come_from_the_font() {
    let mut engine = library(&["text-layout"]).await;
    let mut places = |config: Value, text: &str| {
        let mut settings = json!({"size":1000,"align":"Left"});
        for (key, value) in config.as_object().unwrap() {
            settings[key] = value.clone();
        }
        let out = run(&mut engine, "text-layout", settings, json!({"text":text}));
        each(&out["elements"], "position")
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
    let mut engine = library(&["text-layout"]).await;
    let text = "Two  words,\n\n\tone\u{a0}more line ";
    let mut cut = |unit: &str| {
        let out = run(
            &mut engine,
            "text-layout",
            json!({"unit":unit}),
            json!({"text":text}),
        );
        (
            out["elements"].clone(),
            out["drawing"].clone(),
            out["path"].clone(),
        )
    };
    let (letters, drawing, path) = cut("Characters");
    let characters: String = list(&letters)
        .iter()
        .map(|e| e["text"].as_str().unwrap())
        .collect();
    assert_eq!(characters, "Twowords,onemoreline");
    for (i, letter) in list(&letters).iter().enumerate() {
        assert_eq!(letter["order"], i);
        close(&letter["index"], &json!(i as f64 / 19.), 1e-12);
        assert_eq!(letter["characters"], json!([i + 1, i + 1]));
        assert_eq!(letter["words"][0], letter["words"][1]);
        let line = if i < 9 { 1 } else { 2 };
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
        json!([[1, 3], [4, 9], [10, 16], [17, 20]])
    );
    assert_eq!(
        each(&words, "words"),
        json!([[1, 1], [2, 2], [3, 3], [4, 4]])
    );
    assert_eq!(
        each(&words, "lines"),
        json!([[1, 1], [1, 1], [2, 2], [2, 2]])
    );
    let (lines, ..) = cut("Lines");
    assert_eq!(
        each(&lines, "text"),
        json!(["Two  words,", "one\u{a0}more line"])
    );
    assert_eq!(each(&lines, "characters"), json!([[1, 9], [10, 20]]));
    assert_eq!(each(&lines, "words"), json!([[1, 2], [3, 4]]));
    assert_eq!(each(&lines, "index"), json!([0, 1]));
    assert_eq!(cut("Lines").0[0]["order"], 0);

    for unit in UNITS {
        let (pieces, same_drawing, same_path) = cut(unit);
        close(&same_drawing, &drawing, 3e-6);
        close(&same_path, &path, 3e-6);
        for piece in list(&pieces) {
            let first = piece["characters"][0].as_u64().unwrap() as usize;
            close(
                &piece["position"][1],
                &letters[first - 1]["position"][1],
                0.,
            );
        }
    }
    assert_eq!(list(&drawing["layers"]).len(), 1);
    assert_eq!(drawing["layers"][0]["path"], path);
    assert_eq!(drawing["layers"][0]["fill"], json!([0, 0, 0, 1]));
}

#[tokio::test]
async fn a_character_is_what_a_reader_sees_as_one() {
    let mut engine = library(&["text-layout"]).await;
    let mut set = |text: &str| run(&mut engine, "text-layout", json!({}), json!({"text":text}));
    let texts = |out: &Value| each(&out["elements"], "text");
    let [one, two] = ["Caf\u{e9}", "Cafe\u{301}"].map(&mut set);
    assert_eq!(texts(&two), json!(["C", "a", "f", "e\u{301}"]));
    assert_eq!(one["drawing"], two["drawing"]);
    assert_eq!(
        texts(&set("x\u{323}\u{301}y")),
        json!(["x\u{323}\u{301}", "y"])
    );
    let boxes = set("👨‍👩‍👧🇫🇷字한");
    assert_eq!(texts(&boxes), json!(["👨‍👩‍👧", "🇫🇷", "字", "한"]));
    let drawings = each(&boxes["elements"], "drawing");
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
        assert_eq!(list(&with["elements"]).len(), 2);
    }
    let wide = set("a\u{3000}b");
    assert_eq!(texts(&wide), json!(["a", "b"]));
    let gap = |out: &Value| {
        let at = |i: usize| out["elements"][i]["position"][0].as_f64().unwrap();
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
    let kinds = ["text-layout", "stagger", "select"];
    let mut engine = library(&kinds).await;
    let blank = json!({"drawing":{"layers":[]},"path":{"contours":[]},"elements":[]});
    for text in ["", " ", " \n\t\n", "\u{200b}", "\r\n"] {
        for unit in UNITS {
            let config = json!({"unit":unit});
            let out = run(&mut engine, "text-layout", config, json!({"text":text}));
            assert_eq!(out, blank, "{text:?}");
        }
    }
    let progress = run(&mut engine, "stagger", json!({}), json!({"elements":[]}));
    assert_eq!(progress["progress"], json!([]));
    for progress in [json!([]), json!(0.5)] {
        for by in ["All", "Characters", "Words", "Lines"] {
            let inputs = json!({"elements":[],"progress":progress});
            let out = run(&mut engine, "select", json!({"by":by}), inputs);
            assert_eq!(out, json!({"drawing":{"layers":[]},"elements":[]}));
        }
    }
    let nothing = json!({"drawing":null,"path":null,"elements":null});
    for key in ["text", "position", "size", "leading", "tracking", "color"] {
        let mut inputs = json!({"text":"Hi"});
        inputs[key] = Value::Null;
        let out = run(&mut engine, "text-layout", json!({}), inputs);
        assert_eq!(out, nothing, "{key}");
    }
    let text = run(&mut engine, "text-layout", json!({}), json!({"text":"Hi"}));
    let mut select = |by: &str, key: &str| {
        let mut inputs = json!({"elements":text["elements"]});
        inputs[key] = Value::Null;
        run(&mut engine, "select", json!({"by":by}), inputs)
    };
    for key in [
        "elements", "progress", "first", "count", "shift", "rotation", "scale", "opacity",
    ] {
        let nothing = json!({"drawing":null,"elements":null});
        assert_eq!(select("Words", key), nothing, "{key}");
        let free = matches!(key, "first" | "count");
        assert_eq!(select("All", key) != nothing, free, "{key}");
    }
}

#[tokio::test]
async fn an_edit_reaches_all_lists_in_the_same_frame() {
    let typed = r#"export default {
        outputs: { text: string(), size: number() },
        execute() {
            const n = Math.round(performance.now() / 10), text = "Typing…\nas you\n\nread  é👍 it";
            return { text: [...text].slice(0, n % 40).join(""), size: 100 + n };
        },
    }"#;
    let mut engine = library(&["text-layout", "stagger", "select"]).await;
    engine.register("typed", typed).await.unwrap();
    let mut graph = graph(
        json!([
            {"id":"typed","kind":"typed"},
            {"id":"layout","kind":"text-layout"},
            {"id":"stagger","kind":"stagger","config":{"elapsed":0.17,"offset":0.03,"duration":0.1}},
            {"id":"select","kind":"select"}
        ]),
        &[
            ("typed", "text", "layout", "text"),
            ("typed", "size", "layout", "size"),
            ("layout", "elements", "stagger", "elements"),
            ("layout", "elements", "select", "elements"),
            ("stagger", "progress", "select", "progress"),
        ],
    );
    graph.simulation_hz = 100;
    let mut plan = engine.compile(&graph).unwrap();
    let mut counts = vec![];
    for n in (0..80u64).chain([3, 70, 12]) {
        let frame = plan.run_at(Duration::from_millis(10 * n)).unwrap();
        let elements = list(&frame["layout"]["elements"]);
        assert_eq!(list(&frame["stagger"]["progress"]).len(), elements.len());
        let moved = &frame["select"]["elements"];
        for key in [
            "id",
            "text",
            "index",
            "order",
            "characters",
            "words",
            "lines",
        ] {
            assert_eq!(each(moved, key), each(&frame["layout"]["elements"], key));
        }
        for (element, moved) in elements.iter().zip(list(moved)).take(3) {
            assert_eq!(element, moved);
        }
        if n < 80 {
            counts.push(elements.len());
        } else {
            assert_eq!(elements.len(), counts[n as usize]);
        }
    }
    assert_eq!(counts[..12], [0, 1, 2, 3, 4, 5, 6, 7, 7, 8, 9, 9]);
    assert_eq!(counts[39], 20);
    assert_eq!(counts[40], 0);
}

fn moved(engine: &mut Engine, elements: &Value, config: Value) -> Vec<usize> {
    let mut settings = json!({"progress":0,"shift":[1, 0],"opacity":1});
    for (key, value) in config.as_object().unwrap() {
        settings[key] = value.clone();
    }
    let out = run(engine, "select", settings, json!({"elements":elements}));
    let pairs = list(elements).iter().zip(list(&out["elements"]));
    pairs
        .enumerate()
        .filter(|(_, (before, after))| before != after)
        .map(|(i, (before, after))| {
            let [from, to] = [before, after].map(|e| e["position"][0].as_f64().unwrap());
            assert!((to - from - 1.).abs() < 2e-6);
            i + 1
        })
        .collect()
}

#[tokio::test]
async fn a_range_picks_characters_words_or_lines() {
    let mut engine = library(&["text-layout", "select"]).await;
    let mut cut = |unit: &str| {
        let inputs = json!({"text":"one two\nthree"});
        run(&mut engine, "text-layout", json!({"unit":unit}), inputs)["elements"].clone()
    };
    let [letters, words, lines] = UNITS.map(&mut cut);
    let mut pick = |elements: &Value, by: &str, first: f64, count: f64| {
        let config = json!({"by":by,"first":first,"count":count});
        moved(&mut engine, elements, config)
    };
    let all: Vec<usize> = (1..=11).collect();
    let picks: [(&str, f64, f64, &[usize]); 14] = [
        ("All", 7., 0., &all),
        ("Characters", 2., 3., &[2, 3, 4]),
        ("Characters", 11., 5., &[11]),
        ("Characters", -1., 3., &[1]),
        ("Characters", 2.9, 1.9, &[2]),
        ("Words", 2., 1., &[4, 5, 6]),
        ("Words", 2., 2., &all[3..]),
        ("Lines", 1., 1., &all[..6]),
        ("Lines", 2., 1., &all[6..]),
        ("Lines", 3., 1., &[]),
        ("Words", 1., 0., &[]),
        ("Words", 1., -2., &[]),
        ("Characters", 1e9, 1e9, &[]),
        ("Characters", 1., 1e300, &all),
    ];
    for (by, first, count, expected) in picks {
        assert_eq!(
            pick(&letters, by, first, count),
            expected,
            "{by} {first} {count}"
        );
    }
    assert_eq!(pick(&words, "Characters", 5., 3.), [2, 3]);
    assert_eq!(pick(&words, "Words", 3., 1.), [3]);
    assert_eq!(pick(&words, "Lines", 1., 1.), [1, 2]);
    assert_eq!(pick(&lines, "Words", 2., 1.), [1]);
    assert_eq!(pick(&lines, "Characters", 6., 2.), [1, 2]);
}

#[tokio::test]
async fn each_piece_takes_its_own_progress() {
    let mut engine = library(&["text-layout", "select"]).await;
    let inputs = json!({"text":"one two"});
    let elements = run(&mut engine, "text-layout", json!({}), inputs)["elements"].clone();
    let mut shifts = |config: Value, progress: Value| {
        let mut settings = json!({"shift":[100, 0],"ease":"Linear","opacity":1});
        for (key, value) in config.as_object().unwrap() {
            settings[key] = value.clone();
        }
        let inputs = json!({"elements":elements,"progress":progress});
        let out = run(&mut engine, "select", settings, inputs);
        let pairs = list(&elements).iter().zip(list(&out["elements"]));
        json!(
            pairs
                .map(|(before, after)| {
                    let [from, to] = [before, after].map(|e| e["position"][0].as_f64().unwrap());
                    (1e3 * (to - from)).round() / 1e3
                })
                .collect::<Vec<_>>()
        )
    };
    let all = json!({});
    let word = json!({"by":"Words","first":2});
    let whole = json!([0, 0.2, 0.4, 0.6, 0.8, 1]);
    assert_eq!(
        shifts(all.clone(), whole.clone()),
        json!([100., 80., 60., 40., 20., 0.])
    );
    assert_eq!(
        shifts(all.clone(), json!(0.25)),
        json!([75., 75., 75., 75., 75., 75.])
    );
    assert_eq!(
        shifts(word.clone(), whole.clone()),
        json!([0., 0., 0., 40., 20., 0.])
    );
    assert_eq!(
        shifts(word.clone(), json!([0, 0.5, 1])),
        json!([0., 0., 0., 100., 50., 0.])
    );
    assert_eq!(
        shifts(all.clone(), json!([0, 0.5])),
        json!([100., 50., 0., 0., 0., 0.])
    );
    assert_eq!(
        shifts(all.clone(), json!([0, 0.5, 1, 1, 1, 0.9, 0, 0, 0])),
        json!([100., 50., 0., 0., 0., 10.])
    );
    assert_eq!(shifts(all, json!([])), json!([0., 0., 0., 0., 0., 0.]));
    assert_eq!(
        shifts(word, json!([0, 0.5])),
        json!([0., 0., 0., 0., 0., 0.])
    );
}

#[tokio::test]
async fn a_piece_comes_and_goes_along_its_ease() {
    let mut engine = library(&["text-layout", "select"]).await;
    let inputs = json!({"text":"H"});
    let config = json!({"size":1000});
    let elements = run(&mut engine, "text-layout", config, inputs)["elements"].clone();
    let mut at = |ease: &str, motion: &str, progress: f64| {
        let config = json!({"ease":ease,"motion":motion,"shift":[30, -40],"opacity":0.2});
        let inputs = json!({"elements":elements,"progress":progress});
        run(&mut engine, "select", config, inputs)["elements"][0].clone()
    };
    let [x, y] = [0., -357.];
    for (ease, quarter, half) in [
        ("Linear", 0.75, 0.5),
        ("Smooth", 0.84375, 0.5),
        ("Settle", 0.421875, 0.125),
        ("Overshoot", 0.182_590_312_5, -0.087_697_5),
    ] {
        for (progress, away) in [
            (0., 1.),
            (0.25, quarter),
            (0.5, half),
            (-0.5, 1.5),
            (1.5, -0.5),
        ] {
            for (motion, progress) in [("Arrive", progress), ("Leave", 1. - progress)] {
                let element = at(ease, motion, progress);
                close(
                    &element["position"],
                    &json!([x + 30. * away, y - 40. * away]),
                    1e-6,
                );
                let alpha = 1. - 0.8 * f64::clamp(away, 0., 1.);
                close(
                    &element["drawing"]["layers"][0]["fill"],
                    &json!([0, 0, 0, alpha]),
                    1e-6,
                );
            }
        }
        assert_eq!(at(ease, "Arrive", 1.), elements[0]);
        assert_eq!(at(ease, "Leave", 0.), elements[0]);
    }
}

#[tokio::test]
async fn a_piece_turns_and_grows_around_the_middle_of_its_baseline() {
    let mut engine = library(&["text-layout", "select"]).await;
    let config = json!({"size":1000,"position":[200, 357]});
    let inputs = json!({"text":"H","color":[0.2, 0.4, 0.6, 0.5]});
    let elements = run(&mut engine, "text-layout", config, inputs)["elements"].clone();
    let points = |element: &Value| {
        let knots = &element["drawing"]["layers"][0]["path"]["contours"][0]["knots"];
        let knots: Vec<[f64; 6]> = serde_json::from_value(knots.clone()).unwrap();
        let [x, y] = [0, 1].map(|axis| element["position"][axis].as_f64().unwrap());
        knots
            .iter()
            .map(|k| [k[0] + x, k[1] + y])
            .collect::<Vec<_>>()
    };
    let has = |element: &Value, [x, y]: [f64; 2]| {
        points(element)
            .iter()
            .any(|p| (p[0] - x).hypot(p[1] - y) < 1e-5)
    };
    assert_eq!(elements[0]["position"], json!([200, 0]));
    assert!(has(&elements[0], [200. - 273.5, 0.]));
    assert!(has(&elements[0], [200. + 272.5, 714.]));
    let mut pose = |config: Value| {
        let inputs = json!({"elements":elements,"progress":0});
        run(&mut engine, "select", config, inputs)
    };
    let out = pose(json!({"rotation":90,"scale":0.5,"shift":[10, 20],"opacity":0.5}));
    let turned = &out["elements"][0];
    assert_eq!(turned["position"], json!([210, 20]));
    assert!(has(turned, [210., 20. - 136.75]));
    assert!(has(turned, [210. - 357., 20. + 136.25]));
    close(
        &turned["drawing"]["layers"][0]["fill"],
        &json!([0.2, 0.4, 0.6, 0.25]),
        1e-9,
    );
    let knots = &out["drawing"]["layers"][0]["path"]["contours"][0]["knots"];
    let first = [0, 1].map(|axis| knots[0][axis].as_f64().unwrap());
    assert!(has(turned, first));
    let shrunk = pose(json!({"scale":-3,"opacity":1}));
    assert!(
        points(&shrunk["elements"][0])
            .iter()
            .all(|p| *p == [200., -40.])
    );
    assert_eq!(pose(json!({"opacity":0}))["drawing"], json!({"layers":[]}));
}

#[tokio::test]
async fn pieces_of_any_drawing_fade_and_selects_work_in_a_row() {
    let mut engine = library(&["text-layout", "select"]).await;
    let path = json!({"contours":[{"closed":true,"knots":[[-10,0,0,0,0,0],[10,0,0,0,0,0],[0,20,0,0,0,0]]}]});
    let gradient = |alpha: f64| json!({"gradient":"linear","from":[-10, 0],"to":[10, 0],"stops":[[0, 1, 0, 0, alpha], [1, 0, 0, 1, alpha / 2.]]});
    let element = |x: f64, layers: Value| {
        json!({"id":x.to_string(),"index":0,"order":0,"position":[x, 5],"drawing":{"layers":layers},
            "text":"","characters":[1, 1],"words":[1, 1],"lines":[1, 1]})
    };
    let stroke = |paint: Value| json!({"paint":paint,"width":2,"offset":0,"dash":[],"cap":"round","join":"round"});
    let layers = |alpha: f64| {
        json!([
            {"path":path,"fill":gradient(alpha),"stroke":stroke(json!([0, 0, 0, alpha]))},
            {"path":path,"stroke":stroke(gradient(alpha))}
        ])
    };
    let elements = json!([element(0., layers(1.)), element(100., layers(1.))]);
    let config = json!({"shift":[0, 0],"ease":"Linear"});
    let inputs = json!({"elements":elements,"progress":[0.5, 1]});
    let out = run(&mut engine, "select", config, inputs);
    close(&out["elements"][0]["drawing"]["layers"], &layers(0.5), 1e-9);
    close(&out["elements"][1], &elements[1], 0.);
    let drawn = list(&out["drawing"]["layers"]);
    assert_eq!(drawn.len(), 4);
    assert_eq!(drawn[0]["fill"]["from"], json!([-10, 5]));
    assert_eq!(drawn[2]["fill"]["from"], json!([90, 5]));

    let inputs = json!({"text":"To me"});
    let text = run(&mut engine, "text-layout", json!({}), inputs);
    let mut chain = |elements: &Value, first: u32, shift: Value| {
        let config = json!({"by":"Words","first":first,"progress":0,"opacity":1,"shift":shift});
        run(&mut engine, "select", config, json!({"elements":elements}))
    };
    let once = chain(&text["elements"], 1, json!([0, 10]));
    let twice = chain(&once["elements"], 2, json!([0, -10]));
    let rises: Vec<f64> = list(&twice["elements"])
        .iter()
        .zip(list(&text["elements"]))
        .map(|(a, b)| a["position"][1].as_f64().unwrap() - b["position"][1].as_f64().unwrap())
        .collect();
    close(&json!(rises), &json!([10, 10, -10, -10]), 1e-6);
}

#[tokio::test]
async fn stagger_and_falloff_reveal_a_text_as_in_the_recipes() {
    let kinds = ["text-layout", "stagger", "falloff", "select"];
    let mut engine = library(&kinds).await;
    let inputs = json!({"text":"To be or\nnot"});
    let text = run(&mut engine, "text-layout", json!({}), inputs)["elements"].clone();
    let look = |moved: &Value| -> String {
        let pairs = list(&text).iter().zip(list(moved));
        pairs
            .map(
                |(rest, now)| match &now["drawing"]["layers"][0]["fill"][3] {
                    _ if rest == now => rest["text"].as_str().unwrap(),
                    alpha if alpha.as_f64() == Some(0.) => " ",
                    _ => "·",
                },
            )
            .collect()
    };
    let mut reveal = |kind: &str, port: &str, config: Value, select: Value| {
        let out = if kind == "stagger" {
            run(&mut engine, kind, config, json!({"elements":text}))
        } else {
            let weigh = |one| run(&mut engine, kind, config.clone(), json!({"element":one}));
            let weights: Vec<_> = list(&text).iter().map(weigh).collect();
            json!({port:weights.iter().map(|one| &one[port]).collect::<Vec<_>>()})
        };
        let inputs = json!({"elements":text,"progress":out[port]});
        run(&mut engine, "select", select, inputs)["elements"].clone()
    };
    let by_order = json!({"elapsed":0.39});
    let shown = look(&reveal("stagger", "progress", by_order, json!({})));
    assert_eq!(shown, "Tob······");
    let typewriter = json!({"elapsed":0.085,"duration":0});
    let still = json!({"shift":[0, 0]});
    let shown = look(&reveal("stagger", "progress", typewriter, still));
    assert_eq!(shown, "Tob      ");
    let mut from_center = |elapsed: f64| {
        let config = json!({"elapsed":elapsed,"by":"Distance","from":"Center","offset":0.00045});
        look(&reveal("stagger", "progress", config, json!({})))
    };
    assert_eq!(from_center(0.3), "·······o·");
    assert_eq!(from_center(0.35), "·obeo·not");
    assert_eq!(from_center(0.4), "Tobeornot");
    let x = |i: usize| text[i]["position"][0].as_f64().unwrap();
    let front = json!({"reach":x(3) + 1.,"soft":60});
    let expected: String = (0..9)
        .map(|i| match x(i) - x(3) - 1. {
            gap if gap <= 0. => text[i]["text"].as_str().unwrap(),
            gap if gap < 60. => "·",
            _ => " ",
        })
        .collect();
    let shown = look(&reveal("falloff", "weight", front, json!({})));
    assert_eq!(shown, expected);
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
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
    let mut engine = library(&["text-layout"]).await;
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
    let made = r#"import { assemble, cut, font, pose, silhouette, typeset } from "@gemma/graphics";
        export default {
            outputs: { same: any(), away: any(), places: any(), rows: any(), font: any() },
            execute() {
                const layout = typeset({ text: "AV\n\tH", position: [0, 0], size: 1000, leading: 1, tracking: 0, align: "Left", weight: "Regular" });
                const elements = cut(layout, "Characters", [0, 0, 0, 1]), face = font("Regular"), H = face.glyph("H");
                const away = { shift: [10, 20], rotation: 30, scale: 0.5, opacity: 0.5 };
                return {
                    same: { drawing: assemble(elements), path: silhouette(elements), elements },
                    away: elements.map(element => pose(element, away, 1)),
                    places: layout.letters.map(({ x, y, width }) => [x, y, width]),
                    rows: layout.rows.map(({ y, left, right }) => [y, left, right]),
                    font: [face.em, face.capHeight, face.width(H), face.outline(H).contours.length],
                };
            },
        };"#;
    engine.register_at("made", made, None).unwrap();
    let float = include_str!("fixtures/float.js");
    engine.register_at("float", float, None).unwrap();
    for (kind, file) in [("text-layout", "text-layout.js"), ("select", "select.js")] {
        let source = format!("export {{ default }} from {:?};", package.join(file));
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
        .register_at("text", &library_node("text"), None)
        .unwrap();
    let away = json!({"progress":0,"shift":[10, 20],"rotation":30,"scale":0.5,"opacity":0.5});
    let graph = graph(
        json!([
            {"id":"made","kind":"made"},
            {"id":"text","kind":"text","config":{"text":"AV\n\tH"}},
            {"id":"layout","kind":"text-layout","config":{"size":1000,"leading":1,"align":"Left"}},
            {"id":"away","kind":"select","config":away},
            {"id":"float","kind":"float","config":{"phase":0.5}},
            {"id":"rest","kind":"select"}
        ]),
        &[
            ("text", "text", "layout", "text"),
            ("layout", "elements", "away", "elements"),
            ("layout", "elements", "float", "elements"),
            ("float", "elements", "rest", "elements"),
        ],
    );
    let out = engine.compile(&graph).unwrap().run().unwrap();
    for port in ["drawing", "path", "elements"] {
        assert_eq!(out["made"]["same"][port], out["layout"][port], "{port}");
    }
    assert_eq!(out["made"]["away"], out["away"]["elements"]);
    let places = json!([[0, 143, 639], [599, 143, 600], [1040, -857, 741]]);
    close(&out["made"]["places"], &places, 1e-6);
    let rows = json!([[143, 0, 1199], [-857, 0, 1781]]);
    close(&out["made"]["rows"], &rows, 1e-6);
    assert_eq!(out["made"]["font"], json!([1000, 714, 741, 1]));
    for (i, element) in list(&out["layout"]["elements"]).iter().enumerate() {
        let [x, y] = [0, 1].map(|axis| element["position"][axis].as_f64().unwrap());
        let floating = json!([x, y + 20. * (0.5 + x / 100.).sin()]);
        close(&out["float"]["elements"][i]["position"], &floating, 1e-9);
    }
    assert_eq!(out["rest"], out["float"]);
}

struct Hand {
    live: LiveGraph,
    graph: Graph,
}

impl Hand {
    async fn new(kinds: &[&str], graph: Graph) -> Self {
        let mut engine =
            Engine::for_editor(include_str!("../src/prelude.js"), Duration::from_secs(2)).unwrap();
        for kind in kinds {
            engine.register(kind, library_node(kind)).await.unwrap();
        }
        let live = engine.live(&graph).unwrap();
        let mut hand = Self { live, graph };
        hand.set(json!({}));
        hand
    }

    fn set(&mut self, patch: Value) {
        let node = self.graph.nodes.iter_mut().find(|node| node.id == "n");
        node.unwrap().config.extend(values(patch));
        self.live.update(&self.graph).unwrap();
        let ids: Vec<_> = self.graph.nodes.iter().map(|n| n.id.clone()).collect();
        self.live.refresh(&ids).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
    }

    fn drag(
        &mut self,
        action: &str,
        [width, height]: [f64; 2],
        from: [f64; 2],
        by: [f64; 2],
        shift: bool,
    ) -> Value {
        let scale = 0.22;
        let at = [
            0.5 + from[0] * scale / width,
            0.5 - from[1] * scale / height,
        ];
        let mut patch = Value::Null;
        for (begin, way) in [(true, 0.), (false, 0.5), (false, 1.)] {
            let (dx, dy) = (way * by[0] * scale / width, -way * by[1] * scale / height);
            let (x, y) = ((at[0] + dx).clamp(0., 1.), (at[1] + dy).clamp(0., 1.));
            let event =
                json!({"gesture":"drag","x":x,"y":y,"dx":dx,"dy":dy,"begin":begin,"shift":shift});
            patch = json!(self.live.ui_action("n", action, &event).unwrap());
            self.set(patch.clone());
        }
        patch
    }
}

const PIN: [f64; 2] = [22., 22.];
const STILL: [f64; 2] = [0., 0.];

#[tokio::test]
async fn pins_move_a_text_and_set_its_size() {
    let kinds = ["text", "text-layout"];
    let text = json!([{"id":"t","kind":"text","config":{"text":"HH\nH"}}, {"id":"n","kind":"text-layout","config":{"align":"Left"}}]);
    let mut hand = Hand::new(&kinds, graph(text, &[("t", "text", "n", "text")])).await;
    assert_eq!(hand.drag("move", PIN, STILL, STILL, false), json!({}));
    let moved = hand.drag("move", PIN, STILL, [102., -48.], false);
    assert_eq!(moved, json!({"position":[100, -50]}));
    let fine = hand.drag("move", PIN, STILL, [102., -48.], true);
    assert_eq!(fine, json!({"position":[110, -55]}));
    assert_eq!(hand.drag("resize", PIN, STILL, STILL, false), json!({}));
    let width = |size: f64| 2. * 0.741 * size;
    let grow = [width(200.) - width(160.), 40. * (0.714 + 1.2) / 2.];
    let grown = hand.drag("resize", PIN, STILL, grow, false);
    assert_eq!(grown, json!({"size":200}));
    let shut = hand.drag("resize", PIN, STILL, [-9000., 0.], false);
    assert_eq!(shut, json!({"size":0}));
    assert_eq!(hand.drag("resize", PIN, STILL, grow, false), json!({}));
}

#[tokio::test]
async fn the_text_itself_is_picked_and_shifted_by_hand() {
    let nodes = |unit: &str| {
        json!([
            {"id":"t","kind":"text","config":{"text":"one two\nthree"}},
            {"id":"l","kind":"text-layout","config":{"unit":unit}},
            {"id":"n","kind":"select"}
        ])
    };
    let wires = [
        ("t", "text", "l", "text"),
        ("l", "elements", "n", "elements"),
    ];
    let kinds = ["text", "text-layout", "select"];
    let board = [308., 176.];
    let mut hand = Hand::new(&kinds, graph(nodes("Characters"), &wires)).await;
    let place = |hand: &Hand, i: usize| {
        let position = &hand.live.results()["l"]["elements"][i]["position"];
        [0, 1].map(|axis| position[axis].as_f64().unwrap() + 40. * axis as f64)
    };
    let to = |a: [f64; 2], b: [f64; 2]| [b[0] - a[0], b[1] - a[1]];
    let [o, n, t, h, r] = [0, 1, 3, 7, 8].map(|i| place(&hand, i));

    let shifted = hand.drag("shift", PIN, STILL, [52., 98.], false);
    assert_eq!(shifted, json!({"shift":[50, 60]}));
    assert_eq!(hand.drag("pick", board, n, STILL, false), json!({}));
    let picked = hand.drag("pick", board, n, to(n, t), false);
    assert_eq!(picked, json!({"by":"Characters","first":2,"count":3}));
    let back = hand.drag("pick", board, r, to(r, n), false);
    assert_eq!(back, json!({"by":"Characters","first":2,"count":8}));
    let click = hand.drag("pick", board, h, STILL, false);
    assert_eq!(click, json!({"by":"Characters","first":8,"count":1}));
    let beside = hand.drag("pick", board, [-600., 300.], STILL, false);
    assert_eq!(beside, json!({"by":"Characters","first":1,"count":1}));
    hand.set(json!({"by":"Words"}));
    let word = hand.drag("pick", board, t, to(t, r), false);
    assert_eq!(word, json!({"by":"Words","first":2,"count":2}));
    hand.set(json!({"by":"Lines"}));
    let line = hand.drag("pick", board, o, STILL, false);
    assert_eq!(line, json!({"by":"Lines","first":1,"count":1}));

    for (unit, expected) in [
        ("Words", json!({"by":"Words","first":1,"count":3})),
        ("Lines", json!({"by":"Lines","first":1,"count":2})),
    ] {
        let mut hand = Hand::new(&kinds, graph(nodes(unit), &wires)).await;
        let picked = hand.drag("pick", board, o, to(o, r), false);
        assert_eq!(picked, expected);
    }
}

#[tokio::test]
async fn settings_outside_their_choices_are_refused() {
    let mut engine = library(&["text-layout", "select"]).await;
    for (kind, inputs, key, wrong) in [
        (
            "text-layout",
            json!({"text":"Hi"}),
            "weight",
            json!("Black"),
        ),
        (
            "text-layout",
            json!({"text":"Hi"}),
            "align",
            json!("Justify"),
        ),
        ("text-layout", json!({"text":"Hi"}), "unit", json!("Glyphs")),
        ("text-layout", json!({"text":"Hi"}), "square", json!(0)),
        ("select", json!({"elements":[]}), "by", json!("Glyphs")),
        ("select", json!({"elements":[]}), "motion", json!("Loop")),
        ("select", json!({"elements":[]}), "ease", json!("Bounce")),
    ] {
        let config = values(json!({(key):wrong}));
        let error = engine
            .execute(kind, &config, &values(inputs))
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{kind} {key}: {error}");
    }
}
