use gemma::{Engine, Graph, MediaBuffer, Project, Values};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PICTURE: &str = r#"export default {
    config: { width: 1, height: 1, format: "rgba8", bytes: [] },
    outputs: ({ config: { format } }) => ({ image: texture({ format }) }),
    execute: ({ config: { width, height, format, bytes } }) =>
        ({ image: createTexture({ width, height, format }, bytes) }),
}"#;
const NOTHING: &str = "export default {
    outputs: { image: texture(), value: number(), mode: choice('Over', 'Add', 'Multiply') },
    execute: () => null,
}";

#[derive(Clone, Debug, PartialEq)]
struct Picture {
    width: usize,
    height: usize,
    format: &'static str,
    bytes: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Self {
        let at = (0..width * height).map(|i| pixel(i % width, i / width));
        Self {
            width,
            height,
            format: "rgba8",
            bytes: at.flatten().collect(),
        }
    }

    fn gray(width: usize, height: usize, level: impl Fn(usize, usize) -> u8) -> Self {
        Self {
            width,
            height,
            format: "r8",
            bytes: (0..width * height)
                .map(|i| level(i % width, i / width))
                .collect(),
        }
    }

    fn noise(width: usize, height: usize, seed: u32) -> Self {
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            match state >> 28 {
                0..=2 => 0,
                3..=4 => 255,
                _ => (state >> 16) as u8,
            }
        };
        let bytes: Vec<_> = (0..4 * width * height).map(|_| next()).collect();
        Self {
            width,
            height,
            format: "rgba8",
            bytes,
        }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = 4 * (y * self.width + x);
        self.bytes[i..i + 4].try_into().unwrap()
    }

    fn alpha(&self) -> Vec<u8> {
        self.bytes.iter().skip(3).step_by(4).copied().collect()
    }

    fn node(&self) -> Wire {
        let config = json!({
            "width": self.width, "height": self.height, "format": self.format, "bytes": self.bytes,
        });
        Wire("picture", "image", config)
    }
}

struct Wire(&'static str, &'static str, Value);

fn number(value: f64) -> Wire {
    Wire("@gemma/basics#number", "value", json!({ "value": value }))
}

fn nothing(port: &'static str) -> Wire {
    Wire("nothing", port, json!({}))
}

struct Bench(Engine);

impl Bench {
    async fn new() -> Self {
        let kinds = [COMPOSITE, MASK, "@gemma/basics#number"];
        let nodes = kinds.map(|kind| json!({"id": kind, "kind": kind}));
        let graph = serde_json::from_value(json!({"nodes": nodes})).unwrap();
        let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
        let mut engine = project.engine(&graph).unwrap();
        engine.register("picture", PICTURE).await.unwrap();
        engine.register("nothing", NOTHING).await.unwrap();
        Self(engine)
    }

    fn graph(node: &str, config: Value, wires: Vec<(&str, Wire)>) -> Graph {
        let mut nodes = vec![json!({"id": "n", "kind": node, "config": config})];
        let mut connections = vec![];
        for (port, Wire(kind, output, config)) in wires {
            nodes.push(json!({"id": port, "kind": kind, "config": config}));
            connections.push(json!({
                "from": {"node": port, "port": output}, "to": {"node": "n", "port": port},
            }));
        }
        serde_json::from_value(json!({"nodes": nodes, "connections": connections})).unwrap()
    }

    fn run(
        &mut self,
        node: &str,
        config: Value,
        wires: Vec<(&str, Wire)>,
    ) -> (BTreeMap<String, Values>, Option<Picture>) {
        let graph = Self::graph(node, config, wires);
        let mut plan = self.0.compile(&graph).unwrap();
        let results = plan.run().unwrap();
        let image = &results["n"]["image"];
        if image.is_null() {
            return (results, None);
        }
        let side = |key: &str| image["texture"][key].as_u64().unwrap() as usize;
        assert_eq!(image["texture"]["format"], "rgba8");
        let picture = Picture {
            width: side("width"),
            height: side("height"),
            format: "rgba8",
            bytes: bytes(plan.read_buffer("n", "image", None).unwrap()),
        };
        assert_eq!(picture.bytes.len(), 4 * picture.width * picture.height);
        (results, Some(picture))
    }

    fn composite(&mut self, front: &Picture, back: &Picture, config: Value) -> Picture {
        let wires = vec![("foreground", front.node()), ("background", back.node())];
        self.run(COMPOSITE, config, wires).1.unwrap()
    }

    fn mask(&mut self, image: &Picture, mask: &Picture, config: Value) -> Picture {
        let wires = vec![("image", image.node()), ("mask", mask.node())];
        self.run(MASK, config, wires).1.unwrap()
    }

    fn coverage(&mut self, width: usize, height: usize, mask: &Picture, config: Value) -> Vec<u8> {
        let white = Picture::new(width, height, |_, _| [255; 4]);
        self.mask(&white, mask, config).alpha()
    }
}

const COMPOSITE: &str = "@gemma/graphics#composite";
const MASK: &str = "@gemma/graphics#mask";

fn bytes(buffer: MediaBuffer) -> Vec<u8> {
    match buffer {
        MediaBuffer::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

fn blended(mode: &str, opacity: f64, front: [u8; 4], back: [u8; 4]) -> [f64; 4] {
    let unit = |p: [u8; 4]| p.map(|c| f64::from(c) / 255.);
    let (s, d) = (unit(front), unit(back));
    let (f, b) = (s[3] * opacity.clamp(0., 1.), d[3]);
    let alpha = if mode == "Add" {
        (f + b).min(1.)
    } else {
        f + b - f * b
    };
    let color = |c: usize| {
        let (front, back) = (s[c] * f, d[c] * b);
        let sum = match mode {
            "Over" => front + back * (1. - f),
            "Add" => (front + back).min(1.),
            "Multiply" => front * (1. - b) + back * (1. - f) + front * back,
            _ => unreachable!(),
        };
        if alpha == 0. { 0. } else { sum / alpha }
    };
    [color(0), color(1), color(2), alpha].map(|v| 255. * v)
}

fn assert_rounded(actual: [u8; 4], exact: [f64; 4], place: &str) {
    for (a, e) in actual.into_iter().zip(exact) {
        assert!(
            (f64::from(a) - e).abs() <= 0.5 + 1e-9,
            "{place}: {actual:?}, not {exact:?}"
        );
    }
}

#[tokio::test]
async fn every_mode_matches_its_equation_at_every_pixel() {
    let mut bench = Bench::new().await;
    let (front, back) = (Picture::noise(64, 48, 1), Picture::noise(64, 48, 2));
    for mode in ["Over", "Add", "Multiply"] {
        for opacity in [0.003, 0.25, 0.5, 0.999, 1.] {
            let out = bench.composite(&front, &back, json!({"mode": mode, "opacity": opacity}));
            for (x, y) in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
                let (f, b, pixel) = (front.at(x, y), back.at(x, y), out.at(x, y));
                let place = format!("{mode} {opacity} {f:?} on {b:?}");
                let exact = blended(mode, opacity, f, b);
                if f[3] == 0 {
                    assert_eq!(pixel, b, "{place}");
                } else if exact[3] < 0.5 {
                    assert_eq!(pixel, [0; 4], "{place}");
                } else {
                    assert_rounded(pixel, exact, &place);
                }
            }
        }
    }
}

#[tokio::test]
async fn known_colors_blend_as_in_other_tools() {
    let mut bench = Bench::new().await;
    let one = |p: [u8; 4]| Picture::new(1, 1, move |_, _| p);
    let (red, half, blue) = ([255, 0, 0, 255], [255, 0, 0, 128], [0, 0, 255, 255]);
    let gray = [128, 128, 128, 255];
    for (mode, opacity, front, back, expected) in [
        ("Over", 1., red, blue, red),
        ("Over", 1., half, blue, [128, 0, 127, 255]),
        ("Over", 0.5, red, blue, [128, 0, 128, 255]),
        ("Over", 1., half, half, [255, 0, 0, 192]),
        ("Over", 1., half, [0; 4], half),
        ("Add", 1., red, blue, [255, 0, 255, 255]),
        ("Add", 1., gray, gray, [255, 255, 255, 255]),
        ("Add", 0.5, gray, gray, [192, 192, 192, 255]),
        ("Add", 1., half, [255, 0, 0, 127], red),
        ("Multiply", 1., gray, gray, [64, 64, 64, 255]),
        ("Multiply", 1., [255; 4], blue, blue),
        ("Multiply", 1., red, blue, [0, 0, 0, 255]),
        ("Multiply", 0.5, red, blue, [0, 0, 128, 255]),
        ("Multiply", 1., red, [0; 4], red),
    ] {
        let out = bench.composite(
            &one(front),
            &one(back),
            json!({"mode": mode, "opacity": opacity}),
        );
        assert_eq!(
            out.at(0, 0),
            expected,
            "{mode} {opacity} {front:?} {back:?}"
        );
    }
}

#[tokio::test]
async fn hidden_colors_never_bleed_into_soft_edges() {
    let mut bench = Bench::new().await;
    let front = Picture::new(4, 1, |x, _| {
        if x < 2 {
            [0, 255, 0, 0]
        } else {
            [200, 0, 0, 90]
        }
    });
    let back = Picture::new(4, 1, |x, _| {
        if x % 2 == 0 {
            [0, 255, 0, 0]
        } else {
            [0, 0, 80, 60]
        }
    });
    for mode in ["Over", "Add", "Multiply"] {
        let out = bench.composite(&front, &back, json!({"mode": mode}));
        assert_eq!(out.at(0, 0), [0, 255, 0, 0], "untouched");
        assert_eq!(out.at(1, 0), [0, 0, 80, 60], "untouched");
        assert_eq!(out.at(2, 0), [200, 0, 0, 90]);
        assert_eq!(out.at(3, 0)[1], 0);
    }
    let empty = Picture::new(4, 1, |_, _| [0; 4]);
    let out = bench.composite(&front, &empty, json!({"opacity": 0.001}));
    assert_eq!(out, empty);
}

#[tokio::test]
async fn opacity_is_limited_and_none_of_it_changes_nothing() {
    let mut bench = Bench::new().await;
    let (front, back) = (Picture::noise(16, 9, 3), Picture::noise(16, 9, 4));
    for mode in ["Over", "Add", "Multiply"] {
        for (opacity, same) in [(-3., 0.), (7., 1.)] {
            let wires = vec![
                ("foreground", front.node()),
                ("background", back.node()),
                ("opacity", number(opacity)),
            ];
            let wired = bench
                .run(COMPOSITE, json!({"mode": mode}), wires)
                .1
                .unwrap();
            let set = bench.composite(&front, &back, json!({"mode": mode, "opacity": same}));
            assert_eq!(wired, set, "{mode} {opacity}");
            assert_eq!(set == back, same == 0.);
        }
    }
}

#[tokio::test]
async fn a_mode_cable_overrides_the_selected_key() {
    let mut bench = Bench::new().await;
    let selector = r#"export default {
        config: { selected: "Over" },
        outputs: { mode: choice("Over", "Add", "Multiply") },
        execute: ({ config }) => ({ mode: config.selected }),
    }"#;
    bench.0.register("selector", selector).await.unwrap();
    let front = Picture::new(1, 1, |_, _| [160, 30, 20, 190]);
    let back = Picture::new(1, 1, |_, _| [30, 240, 20, 220]);
    for (key, mode) in [("Add", "Over"), ("Multiply", "Add"), ("Over", "Multiply")] {
        let wires = vec![
            ("foreground", front.node()),
            ("background", back.node()),
            ("mode", Wire("selector", "mode", json!({"selected": mode}))),
        ];
        let wired = bench.run(COMPOSITE, json!({"mode": key}), wires).1.unwrap();
        let selected = bench.composite(&front, &back, json!({"mode": mode}));
        assert_eq!(wired, selected, "cable {mode}, key {key}");
    }
}

#[tokio::test]
async fn the_background_sets_the_frame_and_swapping_keeps_the_register() {
    let mut bench = Bench::new().await;
    for (small, large) in [
        ((3, 3), (8, 5)),
        ((4, 5), (7, 8)),
        ((9, 2), (4, 7)),
        ((1, 1), (2, 2)),
    ] {
        let front = Picture::noise(small.0, small.1, 5);
        let back = Picture::noise(large.0, large.1, 6);
        let start = |frame: usize, size: usize| (frame as i64 - size as i64) / 2;
        let (left, top) = (start(large.0, small.0), start(large.1, small.1));
        for mode in ["Over", "Add", "Multiply"] {
            let out = bench.composite(&front, &back, json!({"mode": mode}));
            assert_eq!((out.width, out.height), large);
            let swapped = bench.composite(&back, &front, json!({"mode": mode}));
            assert_eq!((swapped.width, swapped.height), small);
            for (x, y) in (0..large.1).flat_map(|y| (0..large.0).map(move |x| (x, y))) {
                let (u, v) = (x as i64 - left, y as i64 - top);
                let inside = (0..small.0 as i64).contains(&u) && (0..small.1 as i64).contains(&v);
                if !inside {
                    assert_eq!(out.at(x, y), back.at(x, y), "outside of the foreground");
                    continue;
                }
                let (f, b) = (front.at(u as usize, v as usize), back.at(x, y));
                if f[3] > 0 {
                    assert_rounded(out.at(x, y), blended(mode, 1., f, b), mode);
                }
                if mode != "Over" && f[3] > 0 && b[3] > 0 {
                    assert_eq!(swapped.at(u as usize, v as usize), out.at(x, y), "{mode}");
                } else if mode == "Over" && b[3] == 255 {
                    assert_eq!(swapped.at(u as usize, v as usize), b);
                }
            }
        }
    }
}

#[tokio::test]
async fn composite_says_what_an_empty_input_means() {
    let mut bench = Bench::new().await;
    let picture = Picture::noise(5, 4, 7);
    let resource = |results: &BTreeMap<String, Values>, node: &str| {
        results[node]["image"]["resourceId"].as_u64().unwrap()
    };
    for front in [None, Some(nothing("image"))] {
        let mut wires = vec![("background", picture.node())];
        wires.extend(front.map(|wire| ("foreground", wire)));
        let (results, out) = bench.run(COMPOSITE, json!({"opacity": 0.3}), wires);
        assert_eq!(out.unwrap(), picture);
        assert_eq!(resource(&results, "n"), resource(&results, "background"));
    }
    let clear = Picture::new(5, 4, |_, _| [0; 4]);
    for mode in ["Over", "Add", "Multiply"] {
        let config = json!({"mode": mode, "opacity": 0.3});
        let expected = bench.composite(&picture, &clear, config.clone());
        for back in [None, Some(nothing("image"))] {
            let mut wires = vec![("foreground", picture.node())];
            wires.extend(back.map(|wire| ("background", wire)));
            assert_eq!(
                bench.run(COMPOSITE, config.clone(), wires).1.unwrap(),
                expected
            );
        }
    }
    let both = |more: Vec<(&'static str, Wire)>| {
        let mut wires = vec![
            ("foreground", picture.node()),
            ("background", picture.node()),
        ];
        wires.extend(more);
        wires
    };
    let wires = vec![
        ("background", picture.node()),
        ("opacity", nothing("value")),
    ];
    assert_eq!(bench.run(COMPOSITE, json!({}), wires).1.unwrap(), picture);
    for wires in [
        vec![],
        vec![
            ("foreground", nothing("image")),
            ("background", nothing("image")),
        ],
        both(vec![("opacity", nothing("value"))]),
        both(vec![("mode", nothing("mode"))]),
    ] {
        assert_eq!(bench.run(COMPOSITE, json!({}), wires).1, None);
    }
}

fn luminance([r, g, b, a]: [u8; 4]) -> f64 {
    (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) * f64::from(a) / 255.
}

#[tokio::test]
async fn a_mask_scales_alpha_by_its_alpha_luminance_or_coverage() {
    let mut bench = Bench::new().await;
    let (image, matte) = (Picture::noise(40, 30, 8), Picture::noise(40, 30, 9));
    let gray = Picture::gray(40, 30, |x, y| matte.at(x, y)[0]);
    for (mask, channel) in [
        (&matte, "Alpha"),
        (&matte, "Luminance"),
        (&gray, "Alpha"),
        (&gray, "Luminance"),
    ] {
        for invert in [false, true] {
            let out = bench.mask(&image, mask, json!({"channel": channel, "invert": invert}));
            for (x, y) in (0..30).flat_map(|y| (0..40).map(move |x| (x, y))) {
                let m = matte.at(x, y);
                let level = match (mask.format, channel) {
                    ("r8", _) => f64::from(m[0]),
                    (_, "Alpha") => f64::from(m[3]),
                    _ => (luminance(m) + 0.5 - 1e-9).floor(),
                };
                let level = if invert { 255. - level } else { level };
                let (from, to) = (image.at(x, y), out.at(x, y));
                let alpha = f64::from(from[3]) * level / 255.;
                assert!(
                    (f64::from(to[3]) - alpha).abs() <= 0.5 + 1e-9,
                    "{from:?} {m:?} {to:?}"
                );
                let color = if to[3] == 0 {
                    [0; 3]
                } else {
                    from[..3].try_into().unwrap()
                };
                assert_eq!(to[..3], color);
            }
        }
    }
    let ends = Picture::new(3, 1, |x, _| {
        [[255; 4], [0, 0, 0, 255], [255, 255, 255, 0]][x]
    });
    let config = json!({"channel": "Luminance"});
    assert_eq!(bench.coverage(3, 1, &ends, config), [255, 0, 0]);
}

#[tokio::test]
async fn a_mask_and_its_inverse_share_out_every_pixel() {
    let mut bench = Bench::new().await;
    let matte = Picture::noise(31, 22, 10);
    for channel in ["Alpha", "Luminance"] {
        for feather in [0., 0.4, 7.3, 60.] {
            let mut part = |invert: bool| {
                let config = json!({"channel": channel, "invert": invert, "feather": feather});
                bench.coverage(36, 20, &matte, config)
            };
            let (keep, rest) = (part(false), part(true));
            assert!(keep.iter().zip(&rest).all(|(a, b)| a ^ b == 255));
        }
    }
    let image = Picture::new(31, 22, |x, y| [8 * x as u8, 11 * y as u8, 90, 255]);
    let config = |invert: bool| json!({"invert": invert, "feather": 9});
    let keep = bench.mask(&image, &matte, config(false));
    let rest = bench.mask(&image, &matte, config(true));
    let whole = bench.composite(&keep, &rest, json!({"mode": "Add"}));
    for (a, b) in whole.bytes.iter().zip(&image.bytes) {
        assert!(a.abs_diff(*b) <= 1);
    }
}

fn blurred(line: &[f64], radius: f64) -> Vec<f64> {
    let (n, reach) = (line.len() as i64, radius.floor() as i64);
    let mut line = line.to_vec();
    for _ in 0..3 {
        let at = |x: i64| line[x.clamp(0, n - 1) as usize];
        let sums = (0..n).map(|x| {
            let inside: f64 = (x - reach..=x + reach).map(at).sum();
            let ends = at(x - reach - 1) + at(x + reach + 1);
            (inside + ends * (radius - reach as f64)) / (2. * radius + 1.)
        });
        line = sums.collect();
    }
    line
}

#[tokio::test]
async fn feathering_is_a_soft_blur_of_the_mask() {
    let mut bench = Bench::new().await;
    let (width, height) = (33, 21);
    let matte = Picture::noise(width, height, 11);
    let dots = Picture::new(width, height, |x, y| {
        let inside = (y == 3 && (x == 2 || x > 27)) || (y == 12 && x == 9);
        [255, 255, 255, if inside { 200 } else { 0 }]
    });
    let feathers = [0.6, 3., 6., 13.7, 80., 1000.];
    for (matte, feather) in [&matte, &dots]
        .into_iter()
        .flat_map(|m| feathers.map(|f| (m, f)))
    {
        let radius = feather / 6.;
        let mut rows: Vec<Vec<f64>> = (0..height)
            .map(|y| (0..width).map(|x| f64::from(matte.at(x, y)[3])).collect())
            .collect();
        rows.iter_mut().for_each(|row| *row = blurred(row, radius));
        for x in 0..width {
            let column: Vec<_> = rows.iter().map(|row| row[x]).collect();
            for (y, level) in blurred(&column, radius).into_iter().enumerate() {
                rows[y][x] = level;
            }
        }
        let out = bench.coverage(width, height, matte, json!({"feather": feather}));
        for (a, e) in out.iter().zip(rows.iter().flatten()) {
            assert!((f64::from(*a) - e).abs() <= 0.501, "{feather}: {a} {e}");
        }
    }
    let mut wide =
        |feather: f64| bench.coverage(width, height, &matte, json!({"feather": feather}));
    assert_eq!(wide(1e300), wide(1e6));
}

#[tokio::test]
async fn feather_is_the_width_of_the_soft_edge() {
    let mut bench = Bench::new().await;
    let edge = Picture::gray(200, 3, |x, _| if x < 100 { 255 } else { 0 });
    for feather in [6, 20, 60] {
        let out = bench.coverage(200, 3, &edge, json!({"feather": feather}));
        assert_eq!(out[..200], out[200..400]);
        let row = &out[..200];
        assert!(row.windows(2).all(|pair| pair[0] >= pair[1]), "{row:?}");
        for x in 0..100 {
            let sum = u16::from(row[x]) + u16::from(row[199 - x]);
            assert!(sum.abs_diff(255) <= 1);
        }
        let reach = feather / 2 + 2;
        assert!(row[..100 - reach].iter().all(|v| *v == 255));
        assert!(row[100 + reach..].iter().all(|v| *v == 0));
        let soft = row.iter().filter(|v| (1..255).contains(*v)).count();
        assert!(
            (feather * 7 / 10..=feather + 4).contains(&soft),
            "{feather}: {soft}"
        );
    }
    let sharp = bench.coverage(200, 3, &edge, json!({"feather": 0}));
    assert_eq!(
        bench.coverage(200, 3, &edge, json!({"feather": 0})),
        edge.bytes
    );
    let wires = vec![
        ("image", Picture::new(200, 3, |_, _| [255; 4]).node()),
        ("mask", edge.node()),
        ("feather", number(-5.)),
    ];
    let negative = bench.run(MASK, json!({"feather": 30}), wires).1.unwrap();
    assert_eq!(negative.alpha(), sharp);
}

#[tokio::test]
async fn an_even_mask_stays_even_up_to_the_border() {
    let mut bench = Bench::new().await;
    for level in [255, 77] {
        let even = Picture::gray(24, 16, |_, _| level);
        for feather in [5., 40., 1e6, 1e300] {
            let out = bench.coverage(24, 16, &even, json!({"feather": feather}));
            assert!(
                out.iter().all(|v| *v == level),
                "{level} {feather}: {out:?}"
            );
        }
    }
    let small = Picture::gray(8, 6, |_, _| 255);
    let out = bench.coverage(24, 16, &small, json!({}));
    for (i, v) in out.iter().enumerate() {
        let inside = (8..16).contains(&(i % 24)) && (5..11).contains(&(i / 24));
        assert_eq!(*v, if inside { 255 } else { 0 });
    }
    let soft = bench.coverage(24, 16, &small, json!({"feather": 6}));
    assert!(soft[5 * 24 + 7] > 0 && soft[5 * 24 + 8] < 255);
    assert_eq!(soft[0], 0);
    let large = Picture::gray(64, 16, |x, _| if (18..46).contains(&x) { 255 } else { 0 });
    let out = bench.coverage(24, 16, &large, json!({"feather": 12}));
    assert!(out[0] < 255 && out[0] > 200 && out[12] == 255, "{out:?}");
}

#[tokio::test]
async fn a_moving_mask_keeps_its_shape() {
    let mut bench = Bench::new().await;
    let blob = |shift: usize| {
        Picture::gray(90, 40, move |x, y| {
            let (dx, dy) = (x as f64 - 30. - shift as f64, y as f64 - 19.);
            (255. * (9.5 - dx.hypot(dy)).clamp(0., 1.)).round() as u8
        })
    };
    let config = json!({"feather": 17.3});
    let first = bench.coverage(90, 40, &blob(0), config.clone());
    for shift in [1, 2, 23] {
        let moved = bench.coverage(90, 40, &blob(shift), config.clone());
        for y in 0..40 {
            assert_eq!(
                moved[y * 90 + shift..(y + 1) * 90],
                first[y * 90..(y + 1) * 90 - shift]
            );
        }
    }
}

#[tokio::test]
async fn a_mask_cuts_pixels_anywhere_in_a_buffer() {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"import {{ cut }} from "{}/libraries/graphics/pixels.js";
        export default {{
            outputs: {{ result: any() }},
            execute: () => ({{ result: [0, 1, 2, 3, 4].map(offset => {{
                const all = new Uint8Array(20).fill(64);
                cut({{ data: all.subarray(offset, offset + 12) }}, [0, 127, 255]);
                return Array.from(all);
            }}) }}),
        }};"#,
        env!("CARGO_MANIFEST_DIR")
    );
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    let result = engine.execute("probe", &none, &none).unwrap()["result"].clone();
    for offset in 0..5 {
        let mut expected = [64; 20];
        expected[offset..offset + 4].fill(0);
        expected[offset + 7] = 32;
        assert_eq!(result[offset], json!(expected), "{offset}");
    }
}

#[tokio::test]
async fn mask_says_what_an_empty_input_means() {
    let mut bench = Bench::new().await;
    let picture = Picture::noise(5, 4, 12);
    let config = json!({"invert": true, "feather": 3});
    let (results, out) = bench.run(MASK, config.clone(), vec![("image", picture.node())]);
    assert_eq!(out.unwrap(), picture);
    assert_eq!(results["n"], results["image"]);
    let wires = vec![("image", picture.node()), ("feather", nothing("value"))];
    assert_eq!(bench.run(MASK, config.clone(), wires).1.unwrap(), picture);
    for wires in [
        vec![],
        vec![("mask", picture.node())],
        vec![("image", nothing("image")), ("mask", picture.node())],
        vec![("image", picture.node()), ("mask", nothing("image"))],
        vec![
            ("image", picture.node()),
            ("mask", picture.node()),
            ("feather", nothing("value")),
        ],
    ] {
        assert_eq!(bench.run(MASK, config.clone(), wires).1, None);
    }
}

#[tokio::test]
async fn coverage_pictures_only_fit_the_mask_input() {
    let mut bench = Bench::new().await;
    let gray = Picture::gray(2, 2, |_, _| 9);
    for (node, port, fits) in [
        (COMPOSITE, "foreground", false),
        (COMPOSITE, "background", false),
        (MASK, "image", false),
        (MASK, "mask", true),
    ] {
        let graph = Bench::graph(node, json!({}), vec![(port, gray.node())]);
        assert_eq!(bench.0.check(&graph).is_ok(), fits, "{node} {port}");
    }
}

#[tokio::test]
async fn faces_show_every_kind_of_picture_without_an_error() {
    fn canvases<'a>(value: &'a Value, found: &mut Vec<&'a Vec<Value>>) {
        match value {
            Value::Object(entries) => {
                if let Some(Value::Array(commands)) = entries.get("commands") {
                    found.push(commands);
                }
                entries.values().for_each(|value| canvases(value, found));
            }
            Value::Array(items) => items.iter().for_each(|value| canvases(value, found)),
            _ => {}
        }
    }
    let one = Picture::new(1, 1, |_, _| [9, 8, 7, 0]);
    let line = Picture::noise(400, 1, 13);
    let noise = Picture::noise(300, 200, 14);
    let gray = Picture::gray(300, 200, |x, y| (x * y) as u8);
    let states = [
        (COMPOSITE, json!({}), vec![]),
        (
            COMPOSITE,
            json!({}),
            vec![
                ("foreground", nothing("image")),
                ("opacity", nothing("value")),
            ],
        ),
        (
            COMPOSITE,
            json!({"mode": "Add"}),
            vec![("foreground", one.node()), ("background", line.node())],
        ),
        (
            COMPOSITE,
            json!({}),
            vec![("foreground", noise.node()), ("background", one.node())],
        ),
        (
            COMPOSITE,
            json!({}),
            vec![("background", noise.node()), ("opacity", number(-1e300))],
        ),
        (MASK, json!({}), vec![]),
        (
            MASK,
            json!({}),
            vec![("mask", noise.node()), ("feather", nothing("value"))],
        ),
        (
            MASK,
            json!({}),
            vec![
                ("image", one.node()),
                ("mask", noise.node()),
                ("feather", number(1e300)),
            ],
        ),
        (
            MASK,
            json!({"channel": "Luminance"}),
            vec![("image", noise.node()), ("mask", line.node())],
        ),
        (
            MASK,
            json!({"invert": true}),
            vec![("image", line.node()), ("mask", gray.node())],
        ),
    ];
    for (i, (node, config, wires)) in states.into_iter().enumerate() {
        let graph = Bench::graph(node, config, wires);
        let mut live = Bench::new().await.0.live(&graph).unwrap();
        let shown = &live.displays(&["n".into()]).unwrap()["n"];
        assert_eq!(shown["error"], Value::Null, "{i}: {shown}");
        assert_eq!(live.errors(), &Default::default());
        let mut found = vec![];
        canvases(&shown["widgets"], &mut found);
        assert!(found.len() >= 3, "{i}");
        for commands in found {
            assert!(commands.len() < 1500, "{i}: {}", commands.len());
        }
    }
}

#[tokio::test]
async fn a_failed_picture_leaves_the_controls_and_comes_back_when_it_is_repaired() {
    const INK: &str = r#"export default {
        config: { torn: false }, outputs: { image: texture() },
        execute: ({ config }) => ({ image: createTexture({ width: 4, height: 4 }, () => {
            if (config.torn) throw Error("torn ink");
            return new Uint8Array(64).fill(255);
        }) }),
    }"#;
    for (node, ports, controls) in [
        (COMPOSITE, ["foreground", "background"], ["opacity", "mode"]),
        (MASK, ["image", "mask"], ["feather", "channel"]),
    ] {
        let mut engine = Bench::new().await.0;
        engine.register("ink", INK).await.unwrap();
        let graph = |torn: [bool; 2]| {
            let wire = |i: usize| (ports[i], Wire("ink", "image", json!({"torn": torn[i]})));
            Bench::graph(node, json!({}), vec![wire(0), wire(1)])
        };
        let mut live = engine.live(&graph([false, false])).unwrap();
        let mut presenter = gemma::Presenter::default();
        for torn in [[true, false], [false, true], [true, true], [false, false]] {
            live.update(&graph(torn)).unwrap();
            live.refresh(&["n".into()]).unwrap();
            let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
            let card = &frame.displays["n"];
            assert_eq!(card["error"], Value::Null, "{node} {torn:?}: {card}");
            let drawn = card.to_string();
            for control in controls {
                assert!(drawn.contains(&format!("\"{control}\"")), "{node}: {drawn}");
            }
            let failed = torn.iter().filter(|torn| **torn).count();
            assert_eq!(
                drawn.matches("\"Failed\"").count(),
                failed,
                "{node} {torn:?}: {drawn}"
            );
            let reason = card["media_error"].as_str().unwrap_or_default();
            assert_eq!(reason.contains("torn ink"), failed > 0, "{node}: {reason}");
        }
    }
}
